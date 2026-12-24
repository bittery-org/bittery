import type { DecryptedItem } from "@bittery/shared/types";
import { sendMessage } from "../../lib/messaging";
import { fillInput } from "../recognized";
import { contentState } from "../state";
import type { IdentityField, IdentityFieldType } from "../types";
import { hideAutofillOverlay } from "./credential";
import { hideCreditCardAutofillOverlay } from "./credit-card";
import { hideFieldIcon, showFieldIcon } from "./icon";
import {
	applyAutofillHighlight,
	hideItemsOverlay,
	showAuthStateOverlay,
	showItemsOverlay,
} from "./overlay-utils";
import { updateAutofillTimestamp } from "./timestamp";

// Handle identity field focus
export async function handleIdentityFieldFocus(field: IdentityField) {
	if (
		contentState.currentFocusedIdentityField &&
		contentState.currentFocusedIdentityField !== field
	) {
		hideIdentityAutofillOverlay(contentState.currentFocusedIdentityField);
		hideFieldIcon(contentState.currentFocusedIdentityField);
	}
	if (contentState.currentFocusedField) {
		hideAutofillOverlay(contentState.currentFocusedField);
		hideFieldIcon(contentState.currentFocusedField);
		contentState.currentFocusedField = null;
	}
	if (contentState.currentFocusedCreditCardField) {
		hideCreditCardAutofillOverlay(contentState.currentFocusedCreditCardField);
		hideFieldIcon(contentState.currentFocusedCreditCardField);
		contentState.currentFocusedCreditCardField = null;
	}

	contentState.currentFocusedIdentityField = field;

	const response = await sendMessage({ type: "CHECK_AUTOFILL_AUTH" });
	// A route-level failure reads exactly like a locked vault, which is what the
	// overlay showed before this response was typed.
	const authenticated = response.success && response.authenticated;
	const needsReauth = response.success && response.needsReauth === true;
	const desktopLocked = response.success && response.desktopLocked === true;

	if (contentState.currentFocusedIdentityField !== field) return;

	const handleIconToggle = async () => {
		if (field.overlay) {
			hideIdentityAutofillOverlay(field);
		} else {
			await handleIdentityFieldFocus(field);
		}
	};

	if (!authenticated) {
		field.hasItems = false;
		showFieldIcon(field, false, handleIconToggle);

		if (needsReauth) {
			showIdentityReauthPrompt(field);
		} else if (desktopLocked) {
			showIdentityDesktopUnlockPrompt(field);
		} else {
			showIdentityUnlockPrompt(field);
		}
		return;
	}

	const itemsResponse = await sendMessage({
		type: "GET_AUTOFILL_IDENTITIES",
	});

	if (contentState.currentFocusedIdentityField !== field) return;

	const items = itemsResponse.success ? itemsResponse.items : [];
	const hasItems = items.length > 0;
	field.hasItems = hasItems;

	if (hasItems) {
		showFieldIcon(field, true, handleIconToggle);
		showIdentityAutofillOverlay(field, items);
	} else {
		showFieldIcon(field, false, handleIconToggle);
	}
}

// Handle identity field blur
export function handleIdentityFieldBlur(field: IdentityField) {
	setTimeout(() => {
		if (contentState.currentFocusedIdentityField === field) {
			hideIdentityAutofillOverlay(field);
			hideFieldIcon(field);
			contentState.currentFocusedIdentityField = null;
		}
	}, 200);
}

// Show identity autofill overlay
function showIdentityAutofillOverlay(
	field: IdentityField,
	items: DecryptedItem[],
) {
	showItemsOverlay({
		field,
		items,
		iframeSrc: "identity-autofill-iframe.html",
		readyMessageType: "IDENTITY_IFRAME_READY",
		selectMessageType: "IDENTITY_SELECT",
		itemsMessageType: "IDENTITY_ITEMS",
		filterMessageType: "FILTER_IDENTITIES",
		fieldType: field.type,
		onSelect: handleIdentityAutofillSelect,
		setCurrentIframe: (iframe) => {
			contentState.currentIdentityIframe = iframe;
		},
		keyboardHandler: handleIdentityKeyboardNavigation,
		isAutofilling: () => contentState.isAutofilling,
	});
}

// Hide identity autofill overlay
export function hideIdentityAutofillOverlay(field: IdentityField) {
	hideItemsOverlay(field, {
		iframeSrc: "identity-autofill-iframe.html",
		setCurrentIframe: () => {
			contentState.currentIdentityIframe = null;
		},
		keyboardHandler: handleIdentityKeyboardNavigation,
	});
}

// Handle keyboard navigation for identity overlay
function handleIdentityKeyboardNavigation(event: KeyboardEvent) {
	if (event.key === "Escape") {
		if (contentState.currentFocusedIdentityField) {
			hideIdentityAutofillOverlay(contentState.currentFocusedIdentityField);
			contentState.currentFocusedIdentityField = null;
		}
	}
	if (
		event.key === "ArrowDown" ||
		event.key === "ArrowUp" ||
		event.key === "Enter"
	) {
		if (contentState.currentIdentityIframe) {
			event.preventDefault();
			const iframeOrigin = new URL(contentState.currentIdentityIframe.src)
				.origin;
			const nonce =
				new URL(contentState.currentIdentityIframe.src).searchParams.get(
					"nonce",
				) ?? "";
			contentState.currentIdentityIframe.contentWindow?.postMessage(
				{ type: "KEYBOARD_NAV", key: event.key, nonce },
				iframeOrigin,
			);
		}
	}
}

// Handle identity autofill selection
async function handleIdentityAutofillSelect(
	field: IdentityField,
	item: DecryptedItem,
) {
	await updateAutofillTimestamp();

	contentState.isAutofilling = true;

	const address = item.addresses?.[0];
	const values: Record<IdentityFieldType, string | undefined> = {
		name: [item.firstName, item.lastName].filter(Boolean).join(" "),
		firstName: item.firstName,
		lastName: item.lastName,
		email: item.email,
		phone: item.phoneNumbers?.[0]?.number,
		street: address?.street,
		city: address?.city,
		state: address?.state,
		postalCode: address?.zip,
		country: address?.country,
		dateOfBirth: item.dateOfBirth,
	};
	for (const { input, type } of contentState.detectedIdentityFields.values()) {
		const value = values[type];
		if (input.form !== field.input.form || !value) continue;
		fillInput(input, value);
		applyAutofillHighlight(input);
	}

	setTimeout(() => {
		contentState.isAutofilling = false;
	}, 100);

	hideIdentityAutofillOverlay(field);
	contentState.currentFocusedIdentityField = null;
}

// Show unlock prompt for identity fields
function showIdentityUnlockPrompt(field: IdentityField) {
	showAuthStateOverlay(field, {
		iframeSrc: "identity-autofill-iframe.html",
		readyMessageType: "IDENTITY_IFRAME_READY",
		state: "NEEDS_UNLOCK",
	});
}

// Show desktop unlock prompt for identity fields
function showIdentityDesktopUnlockPrompt(field: IdentityField) {
	showAuthStateOverlay(field, {
		iframeSrc: "identity-autofill-iframe.html",
		readyMessageType: "IDENTITY_IFRAME_READY",
		state: "NEEDS_DESKTOP_UNLOCK",
	});
}

// Show re-auth prompt for identity fields
function showIdentityReauthPrompt(field: IdentityField) {
	showAuthStateOverlay(field, {
		iframeSrc: "identity-autofill-iframe.html",
		readyMessageType: "IDENTITY_IFRAME_READY",
		state: "NEEDS_REAUTH",
	});
}
