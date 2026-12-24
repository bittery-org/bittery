import type { FieldValue } from "../lib/field-detection/purpose";

export type CredentialFieldType = "username" | "password" | "otp";

export type CreditCardFieldType = Extract<FieldValue, `card${string}`>;

export type IdentityFieldType = Exclude<
	FieldValue,
	CreditCardFieldType | "username" | "currentPassword" | "newPassword" | "code"
>;

interface BaseAutofillField {
	input: HTMLInputElement;
	overlay?: HTMLElement;
	icon?: HTMLElement;
	messageHandler?: (event: MessageEvent) => void;
	inputHandler?: (event: Event) => void;
	repositionCleanup?: () => void;
	hasItems?: boolean;
}

export interface CredentialField extends BaseAutofillField {
	type: CredentialFieldType;
}

export interface CreditCardField extends BaseAutofillField {
	type: CreditCardFieldType;
}

export interface IdentityField extends BaseAutofillField {
	type: IdentityFieldType;
}

export type AutofillField = CredentialField | CreditCardField | IdentityField;

export interface CapturedCredentials {
	username: string;
	password: string;
	url: string;
	hostname: string;
	usernameField?: HTMLInputElement;
	passwordField?: HTMLInputElement;
}

export interface PendingRequest {
	url: string;
	method: string;
	body: Document | XMLHttpRequestBodyInit | BodyInit | null | undefined;
	timestamp: number;
	form?: HTMLFormElement;
}

export interface ActiveSavePrompt {
	shadowHost: HTMLElement;
	messageHandler: (event: MessageEvent) => void;
}
