import {
	createEnhancedObserver,
	observeShadowRoots,
} from "../lib/field-detection/observers";
import type { FieldMeaning } from "../lib/field-detection/purpose";
import {
	cleanupDetachedAutofillState,
	handleCreditCardFieldBlur,
	handleCreditCardFieldFocus,
	handleFieldBlur,
	handleFieldFocus,
	handleIdentityFieldBlur,
	handleIdentityFieldFocus,
	prewarmOverlay,
} from "./autofill";
import {
	disableChromeAutofill,
	disableChromeAutofillForCreditCard,
	disableChromeAutofillForIdentity,
	injectAutofillBlockerStyles,
} from "./browser-autofill";
import { attachFormSubmitListeners } from "./capture";
import { isLoginName, recognize } from "./recognized";
import { contentState, DETECTION_DEBOUNCE_MS } from "./state";
import type {
	CredentialFieldType,
	CreditCardFieldType,
	IdentityFieldType,
} from "./types";

/** What Bittery offers at a field. A new password and a newsletter get nothing. */
type Offer =
	| { list: "credential"; type: CredentialFieldType }
	| { list: "creditCard"; type: CreditCardFieldType }
	| { list: "identity"; type: IdentityFieldType };

function offerFor(meaning: FieldMeaning | undefined): Offer | null {
	if (!meaning || meaning.purpose === "newsletter") return null;
	const { value } = meaning;
	switch (value) {
		case "username":
			return isLoginName(meaning)
				? { list: "credential", type: "username" }
				: null;
		case "currentPassword":
			return { list: "credential", type: "password" };
		case "newPassword":
			return null;
		case "code":
			return { list: "credential", type: "otp" };
		case "cardNumber":
		case "cardName":
		case "cardExpiry":
		case "cardExpiryMonth":
		case "cardExpiryYear":
		case "cardCvv":
			return { list: "creditCard", type: value };
		default:
			return { list: "identity", type: value };
	}
}

/** Recognizes the fields of a page and offers what fits at each of them. */
export function detectFields(root: Document | ShadowRoot = document) {
	recognize(root);
	for (const [input, meaning] of contentState.recognized) {
		if (input.getRootNode() !== root) continue;
		const { form } = input;
		if (
			form &&
			meaning.value.endsWith("Password") &&
			!contentState.processedForms.has(form)
		) {
			attachFormSubmitListeners(form);
			contentState.processedForms.add(form);
		}
		const offer = offerFor(meaning);
		if (offer) register(input, offer);
	}
	scanForShadowRoots(root);
}

function register(input: HTMLInputElement, offer: Offer) {
	if (
		contentState.detectedFields.has(input) ||
		contentState.detectedCreditCardFields.has(input) ||
		contentState.detectedIdentityFields.has(input)
	) {
		return;
	}
	prewarmOverlay(offer.list);
	switch (offer.list) {
		case "credential":
			contentState.detectedFields.set(input, { input, type: offer.type });
			disableChromeAutofill(input, offer.type);
			input.setAttribute("data-bittery-detected", "true");
			if (input.form) {
				input.form.setAttribute("autocomplete", "off");
				input.form.setAttribute("data-lpignore", "true"); // LastPass ignore
			}
			injectAutofillBlockerStyles();
			break;
		case "creditCard":
			contentState.detectedCreditCardFields.set(input, {
				input,
				type: offer.type,
			});
			disableChromeAutofillForCreditCard(input);
			break;
		case "identity":
			contentState.detectedIdentityFields.set(input, {
				input,
				type: offer.type,
			});
			disableChromeAutofillForIdentity(input);
			break;
	}
	input.addEventListener("focus", () => showOffer(input));
	input.addEventListener("blur", () => hideOffer(input));
}

/** A page can turn its login into a sign-up. Then the field no longer offers what it did. */
function showOffer(input: HTMLInputElement) {
	const list = offerFor(contentState.recognized.get(input))?.list;
	const credential = contentState.detectedFields.get(input);
	const card = contentState.detectedCreditCardFields.get(input);
	const identity = contentState.detectedIdentityFields.get(input);
	if (list === "credential" && credential) handleFieldFocus(credential);
	else if (list === "creditCard" && card) handleCreditCardFieldFocus(card);
	else if (list === "identity" && identity) handleIdentityFieldFocus(identity);
}

function hideOffer(input: HTMLInputElement) {
	const credential = contentState.detectedFields.get(input);
	const card = contentState.detectedCreditCardFields.get(input);
	const identity = contentState.detectedIdentityFields.get(input);
	if (credential) handleFieldBlur(credential);
	else if (card) handleCreditCardFieldBlur(card);
	else if (identity) handleIdentityFieldBlur(identity);
}

/**
 * Pages hide the password until the user name is there, or keep a field read-only until somebody
 * enters it. The observer sees neither, so an unknown field is looked at when it gets the focus.
 */
export function setupFocusDetection() {
	document.addEventListener("focusin", (event) => {
		const input = event.composedPath()[0];
		if (!(input instanceof HTMLInputElement)) return;
		if (contentState.recognized.has(input)) return;
		detectFields(input.getRootNode() as Document | ShadowRoot);
		showOffer(input);
	});
}

/**
 * Scan for existing shadow roots in the document
 */
function scanForShadowRoots(root: Document | ShadowRoot = document) {
	const elements = root.querySelectorAll("*");
	for (const element of elements) {
		if (
			element.shadowRoot &&
			!contentState.observedShadowRoots.has(element.shadowRoot)
		) {
			contentState.observedShadowRoots.add(element.shadowRoot);
			// Detect fields within shadow root
			detectFields(element.shadowRoot);
			// Set up observer for this shadow root
			setupShadowRootObserver(element.shadowRoot);
		}
	}
}

/**
 * Set up mutation observer for a shadow root
 */
function setupShadowRootObserver(shadowRoot: ShadowRoot) {
	createEnhancedObserver(() => {
		// Debounce detection
		if (contentState.detectionTimeout) {
			clearTimeout(contentState.detectionTimeout);
		}
		contentState.detectionTimeout = setTimeout(() => {
			cleanupDetachedAutofillState();
			detectFields(shadowRoot);
		}, DETECTION_DEBOUNCE_MS);
	}, shadowRoot);
}

// Set up watcher for dynamically attached shadow roots
export function setupShadowRootWatcher() {
	observeShadowRoots((shadowRoot, _host) => {
		if (!contentState.observedShadowRoots.has(shadowRoot)) {
			contentState.observedShadowRoots.add(shadowRoot);
			// Small delay to allow shadow DOM content to initialize
			setTimeout(() => {
				detectFields(shadowRoot);
				setupShadowRootObserver(shadowRoot);
			}, 50);
		}
	});
}

export function setupDynamicDetectionObserver() {
	// Watch for dynamic content with enhanced observer
	createEnhancedObserver(() => {
		// Debounce detection to prevent excessive processing
		if (contentState.detectionTimeout) {
			clearTimeout(contentState.detectionTimeout);
		}
		contentState.detectionTimeout = setTimeout(() => {
			cleanupDetachedAutofillState();
			detectFields();
		}, DETECTION_DEBOUNCE_MS);
	}, document);
}
