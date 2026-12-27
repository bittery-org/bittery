import type { PageValue } from "@bittery/client-runtime/client";
export type FillKind = "login" | "card" | "person";

/** Which kind of Item has it. */
export const KIND_OF: Record<PageValue, FillKind> = {
	userName: "login",
	password: "login",
	oneTimeCode: "login",
	cardNumber: "card",
	cardName: "card",
	cardExpiry: "card",
	cardCvv: "card",
	name: "person",
	firstName: "person",
	lastName: "person",
	email: "person",
	phone: "person",
	street: "person",
	city: "person",
	state: "person",
	postalCode: "person",
	country: "person",
	dateOfBirth: "person",
};

/** A new password comes from no Item. */
export type WantedValue = PageValue | "newPassword";

export type ToFillPage = { value: WantedValue; text: string }[];
