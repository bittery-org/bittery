import { parseExpiryDate } from "@bittery/shared/credit-card";
import type { DecryptedItem } from "@bittery/shared/types";
import { sendMessage } from "../../lib/messaging";
import { fillInput } from "../recognized";
import { contentState } from "../state";
import type { CreditCardField, CreditCardFieldType } from "../types";
import { hideAutofillOverlay } from "./credential";
import { hideFieldIcon, showFieldIcon } from "./icon";
import {
	applyAutofillHighlight,
	hideItemsOverlay,
	showAuthStateOverlay,
	showItemsOverlay,
} from "./overlay-utils";
import { updateAutofillTimestamp } from "./timestamp";

// Handle credit card field focus
export async function handleCreditCardFieldFocus(field: CreditCardField) {
	if (
		contentState.currentFocusedCreditCardField &&
		contentState.currentFocusedCreditCardField !== field
	) {
		hideCreditCardAutofillOverlay(contentState.currentFocusedCreditCardField);
		hideFieldIcon(contentState.currentFocusedCreditCardField);
	}
	if (contentState.currentFocusedField) {
		hideAutofillOverlay(contentState.currentFocusedField);
		hideFieldIcon(contentState.currentFocusedField);
		contentState.currentFocusedField = null;
	}

	contentState.currentFocusedCreditCardField = field;

	const response = await sendMessage({ type: "CHECK_AUTOFILL_AUTH" });
	// A route-level failure reads exactly like a locked vault, which is what the
	// overlay showed before this response was typed.
	const authenticated = response.success && response.authenticated;
	const needsReauth = response.success && response.needsReauth === true;
	const desktopLocked = response.success && response.desktopLocked === true;

	if (contentState.currentFocusedCreditCardField !== field) return;

	const handleIconToggle = async () => {
		if (field.overlay) {
			hideCreditCardAutofillOverlay(field);
		} else {
			await handleCreditCardFieldFocus(field);
		}
	};

	if (!authenticated) {
		field.hasItems = false;
		showFieldIcon(field, false, handleIconToggle);

		if (needsReauth) {
			showCreditCardReauthPrompt(field);
		} else if (desktopLocked) {
			showCreditCardDesktopUnlockPrompt(field);
		} else {
			showCreditCardUnlockPrompt(field);
		}
		return;
	}

	const itemsResponse = await sendMessage({
		type: "GET_AUTOFILL_CREDIT_CARDS",
	});

	if (contentState.currentFocusedCreditCardField !== field) return;

	const items = itemsResponse.success ? itemsResponse.items : [];
	const hasItems = items.length > 0;
	field.hasItems = hasItems;

	if (hasItems) {
		showFieldIcon(field, true, handleIconToggle);
		showCreditCardAutofillOverlay(field, items);
	} else {
		showFieldIcon(field, false, handleIconToggle);
	}
}

// Handle credit card field blur
export function handleCreditCardFieldBlur(field: CreditCardField) {
	setTimeout(() => {
		if (contentState.currentFocusedCreditCardField === field) {
			hideCreditCardAutofillOverlay(field);
			hideFieldIcon(field);
			contentState.currentFocusedCreditCardField = null;
		}
	}, 200);
}

// Show credit card autofill overlay
function showCreditCardAutofillOverlay(
	field: CreditCardField,
	items: DecryptedItem[],
) {
	showItemsOverlay({
		field,
		items,
		iframeSrc: "credit-card-autofill-iframe.html",
		readyMessageType: "CC_IFRAME_READY",
		selectMessageType: "CREDIT_CARD_SELECT",
		itemsMessageType: "CREDIT_CARD_ITEMS",
		filterMessageType: "FILTER_CREDIT_CARDS",
		fieldType: field.type,
		onSelect: handleCreditCardAutofillSelect,
		setCurrentIframe: (iframe) => {
			contentState.currentCreditCardIframe = iframe;
		},
		keyboardHandler: handleCreditCardKeyboardNavigation,
		isAutofilling: () => contentState.isAutofilling,
	});
}

// Hide credit card autofill overlay
export function hideCreditCardAutofillOverlay(field: CreditCardField) {
	hideItemsOverlay(field, {
		iframeSrc: "credit-card-autofill-iframe.html",
		setCurrentIframe: () => {
			contentState.currentCreditCardIframe = null;
		},
		keyboardHandler: handleCreditCardKeyboardNavigation,
	});
}

// Handle keyboard navigation for credit card overlay
function handleCreditCardKeyboardNavigation(event: KeyboardEvent) {
	if (event.key === "Escape") {
		if (contentState.currentFocusedCreditCardField) {
			hideCreditCardAutofillOverlay(contentState.currentFocusedCreditCardField);
			contentState.currentFocusedCreditCardField = null;
		}
	}
	if (
		event.key === "ArrowDown" ||
		event.key === "ArrowUp" ||
		event.key === "Enter"
	) {
		if (contentState.currentCreditCardIframe) {
			event.preventDefault();
			const iframeOrigin = new URL(contentState.currentCreditCardIframe.src)
				.origin;
			const nonce =
				new URL(contentState.currentCreditCardIframe.src).searchParams.get(
					"nonce",
				) ?? "";
			contentState.currentCreditCardIframe.contentWindow?.postMessage(
				{ type: "KEYBOARD_NAV", key: event.key, nonce },
				iframeOrigin,
			);
		}
	}
}

// Handle credit card autofill selection
async function handleCreditCardAutofillSelect(
	field: CreditCardField,
	item: DecryptedItem,
) {
	await updateAutofillTimestamp();

	contentState.isAutofilling = true;

	const expiry = parseExpiryDate(item.expiryDate ?? "");
	const values: Record<CreditCardFieldType, string | undefined> = {
		cardNumber: item.cardNumber,
		cardExpiry: item.expiryDate,
		cardExpiryMonth: expiry?.month.toString().padStart(2, "0"),
		cardExpiryYear: expiry?.year.toString(),
		cardCvv: item.cvv,
		cardName: item.cardholderName,
	};
	for (const {
		input,
		type,
	} of contentState.detectedCreditCardFields.values()) {
		if (input.form !== field.input.form) continue;
		// A field for two digits of the year gets the last two.
		const value =
			type === "cardExpiryYear" && input.maxLength === 2
				? values[type]?.slice(-2)
				: values[type];
		if (!value) continue;
		fillInput(input, value);
		applyAutofillHighlight(input);
	}

	setTimeout(() => {
		contentState.isAutofilling = false;
	}, 100);

	hideCreditCardAutofillOverlay(field);
	contentState.currentFocusedCreditCardField = null;
}

// Show unlock prompt for credit card fields
function showCreditCardUnlockPrompt(field: CreditCardField) {
	showAuthStateOverlay(field, {
		iframeSrc: "credit-card-autofill-iframe.html",
		readyMessageType: "CC_IFRAME_READY",
		state: "NEEDS_UNLOCK",
	});
}

// Show desktop unlock prompt for credit card fields
function showCreditCardDesktopUnlockPrompt(field: CreditCardField) {
	showAuthStateOverlay(field, {
		iframeSrc: "credit-card-autofill-iframe.html",
		readyMessageType: "CC_IFRAME_READY",
		state: "NEEDS_DESKTOP_UNLOCK",
	});
}

// Show re-auth prompt for credit card fields
function showCreditCardReauthPrompt(field: CreditCardField) {
	showAuthStateOverlay(field, {
		iframeSrc: "credit-card-autofill-iframe.html",
		readyMessageType: "CC_IFRAME_READY",
		state: "NEEDS_REAUTH",
	});
}
