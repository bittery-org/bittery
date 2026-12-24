import { generateTotp } from "@bittery/shared/totp";
import type { DecryptedItem } from "@bittery/shared/types";
import { hostnameMatches } from "../../lib/hostname";
import { sendMessage } from "../../lib/messaging";
import { fieldsToFill, fillInput, recognize } from "../recognized";
import { contentState } from "../state";
import type { CredentialField } from "../types";
import { hideFieldIcon, showFieldIcon } from "./icon";
import {
	hideItemsOverlay,
	showAuthStateOverlay,
	showItemsOverlay,
} from "./overlay-utils";
import { updateAutofillTimestamp } from "./timestamp";

// Handle field focus
export async function handleFieldFocus(field: CredentialField) {
	if (
		contentState.currentFocusedField &&
		contentState.currentFocusedField !== field
	) {
		hideAutofillOverlay(contentState.currentFocusedField);
		hideFieldIcon(contentState.currentFocusedField);
	}

	contentState.currentFocusedField = field;

	const response = await sendMessage({ type: "CHECK_AUTOFILL_AUTH" });
	// A route-level failure reads exactly like a locked vault, which is what the
	// overlay showed before this response was typed.
	const authenticated = response.success && response.authenticated;
	const needsReauth = response.success && response.needsReauth === true;
	const desktopLocked = response.success && response.desktopLocked === true;

	if (contentState.currentFocusedField !== field) return;

	const handleIconToggle = async () => {
		if (field.overlay) {
			hideAutofillOverlay(field);
		} else {
			await handleFieldFocus(field);
		}
	};

	if (!authenticated) {
		field.hasItems = false;
		showFieldIcon(field, false, handleIconToggle);

		if (needsReauth) {
			showReauthPrompt(field);
		} else if (desktopLocked) {
			showDesktopUnlockPrompt(field);
		} else {
			showUnlockPrompt(field);
		}
		return;
	}

	const itemsResponse = await sendMessage({
		type: "GET_AUTOFILL_ITEMS",
		payload: { hostname: new URL(window.location.href).hostname },
	});

	if (contentState.currentFocusedField !== field) return;

	const items = itemsResponse.success ? itemsResponse.items : [];
	const hasItems = items.length > 0;
	field.hasItems = hasItems;

	if (hasItems) {
		showFieldIcon(field, true, handleIconToggle);
		showAutofillOverlay(field, items);
	} else {
		showFieldIcon(field, false, handleIconToggle);
	}
}

// Handle field blur
export function handleFieldBlur(field: CredentialField) {
	setTimeout(() => {
		if (contentState.currentFocusedField === field) {
			hideAutofillOverlay(field);
			hideFieldIcon(field);
			contentState.currentFocusedField = null;
		}
	}, 200);
}

// Show autofill overlay
function showAutofillOverlay(field: CredentialField, items: DecryptedItem[]) {
	showItemsOverlay({
		field,
		items,
		iframeSrc: "autofill-iframe.html",
		readyMessageType: "IFRAME_READY",
		selectMessageType: "AUTOFILL_SELECT",
		itemsMessageType: "AUTOFILL_ITEMS",
		filterMessageType: "FILTER_ITEMS",
		fieldType: field.type,
		onSelect: handleAutofillSelect,
		setCurrentIframe: (iframe) => {
			contentState.currentAutofillIframe = iframe;
		},
		keyboardHandler: handleKeyboardNavigation,
		isAutofilling: () => contentState.isAutofilling,
	});
}

// Hide autofill overlay
export function hideAutofillOverlay(field: CredentialField) {
	hideItemsOverlay(field, {
		iframeSrc: "autofill-iframe.html",
		setCurrentIframe: () => {
			contentState.currentAutofillIframe = null;
		},
		keyboardHandler: handleKeyboardNavigation,
	});
}

// Handle keyboard navigation
function handleKeyboardNavigation(event: KeyboardEvent) {
	if (event.key === "Escape") {
		if (contentState.currentFocusedField) {
			hideAutofillOverlay(contentState.currentFocusedField);
			contentState.currentFocusedField = null;
		}
	}
	if (
		event.key === "ArrowDown" ||
		event.key === "ArrowUp" ||
		event.key === "Enter"
	) {
		if (contentState.currentAutofillIframe) {
			event.preventDefault();
			const iframeOrigin = new URL(contentState.currentAutofillIframe.src)
				.origin;
			const nonce =
				new URL(contentState.currentAutofillIframe.src).searchParams.get(
					"nonce",
				) ?? "";
			contentState.currentAutofillIframe.contentWindow?.postMessage(
				{ type: "KEYBOARD_NAV", key: event.key, nonce },
				iframeOrigin,
			);
		}
	}
}

const formsOfThePage = () =>
	new Set(Array.from(contentState.recognized.keys(), (input) => input.form));

/** The code may stand in a form of its own, beside the one for the login. */
async function fillCode(
	form: HTMLFormElement | null,
	item: DecryptedItem,
): Promise<boolean> {
	if (!item.totpSecret) return false;
	const inputs =
		[form, ...formsOfThePage()]
			.map((candidate) => fieldsToFill(candidate, "code"))
			.find(({ length }) => length > 0) ?? [];
	const [first] = inputs;
	if (!first) return false;

	try {
		const { code } = await generateTotp({
			secret: item.totpSecret,
			algorithm: item.totpAlgorithm,
			digits: item.totpDigits,
			period: item.totpPeriod,
		});
		if (first.maxLength !== 1) {
			fillInput(first, code);
			return true;
		}
		for (const [index, input] of inputs.entries()) {
			fillInput(input, code[index] ?? "");
		}
		return true;
	} catch (error) {
		console.warn("Failed to autofill TOTP code:", error);
		return false;
	}
}

/** Fills in the login of one form. A field for a new password never gets the old one. */
async function fillLogin(
	form: HTMLFormElement | null,
	item: DecryptedItem,
): Promise<boolean> {
	let isFilled = false;
	for (const [field, value] of [
		["username", item.username],
		["currentPassword", item.password],
	] as const) {
		if (!value) continue;
		for (const input of fieldsToFill(form, field)) {
			fillInput(input, value);
			isFilled = true;
		}
	}
	return (await fillCode(form, item)) || isFilled;
}

// Handle autofill selection
async function handleAutofillSelect(
	field: CredentialField,
	item: DecryptedItem,
) {
	await updateAutofillTimestamp();

	contentState.isAutofilling = true;

	if (field.type === "otp") await fillCode(field.input.form, item);
	else await fillLogin(field.input.form, item);

	setTimeout(() => {
		contentState.isAutofilling = false;
	}, 100);

	hideAutofillOverlay(field);
	contentState.currentFocusedField = null;
}

/**
 * Fills a login into the page without a field that somebody has chosen, for the "Fill" of the
 * popup. Returns whether there was something to fill in.
 */
export async function fillCredentialItem(
	item: DecryptedItem,
): Promise<boolean> {
	// The popup resolved the item against the tab it saw at open time; the tab
	// may have navigated since. Never write secrets to a non-matching origin.
	if (!hostnameMatches(item.url ?? "", window.location.hostname)) {
		return false;
	}

	await updateAutofillTimestamp();

	contentState.isAutofilling = true;
	try {
		recognize(document);
		const forms = [...formsOfThePage()];
		const form =
			forms.find((one) => fieldsToFill(one, "currentPassword").length > 0) ??
			forms.find((one) => fieldsToFill(one, "username").length > 0) ??
			null;
		return await fillLogin(form, item);
	} finally {
		setTimeout(() => {
			contentState.isAutofilling = false;
		}, 100);
	}
}

// Show unlock prompt (when extension is locked)
function showUnlockPrompt(field: CredentialField) {
	showAuthStateOverlay(field, {
		iframeSrc: "autofill-iframe.html",
		readyMessageType: "IFRAME_READY",
		state: "NEEDS_UNLOCK",
	});
}

// Show desktop unlock prompt (when a connected desktop app holds the lock)
function showDesktopUnlockPrompt(field: CredentialField) {
	showAuthStateOverlay(field, {
		iframeSrc: "autofill-iframe.html",
		readyMessageType: "IFRAME_READY",
		state: "NEEDS_DESKTOP_UNLOCK",
	});
}

// Show re-authentication prompt
function showReauthPrompt(field: CredentialField) {
	showAuthStateOverlay(field, {
		iframeSrc: "autofill-iframe.html",
		readyMessageType: "IFRAME_READY",
		state: "NEEDS_REAUTH",
	});
}
