import { afterEach, expect, test } from "bun:test";
import { I18nProvider } from "@bittery/i18n/react/browser";
import type { SharedItemPayload } from "@bittery/shared/types";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { SharedItem } from "./shared-item";

afterEach(cleanup);

/** Every field of a shared Item. A new one fails the type check here. */
const EVERYTHING: Required<SharedItemPayload> = {
	title: "shown above",
	category: "login",
	url: "https://first.example.com",
	urls: ["https://second.example.com", "https://third.example.com"],
	username: "alice",
	password: "secret password",
	notes: "several\nlines",
	note: "a secure note",
	customFields: [
		{ id: "1", label: "Pin", value: "4711", type: "password" },
		{ id: "2", label: "Branch", value: "Berlin", type: "text" },
		{ id: "3", label: "Help", value: "help.example.com", type: "url" },
		{ id: "4", label: "Contact", value: "help@example.com", type: "email" },
	],
	cardholderName: "Alice Example",
	cardNumber: "4111111111111111",
	cvv: "123",
	pin: "4711",
	expiryDate: "12/30",
	billingAddress: "Billing Street 1",
	firstName: "Alice",
	middleName: "B.",
	lastName: "Example",
	email: "alice@example.com",
	addresses: [
		{
			id: "1",
			street: "Main Street 1",
			city: "Berlin",
			state: "BE",
			zip: "10115",
			country: "Germany",
		},
	],
	phoneNumbers: [
		{ id: "1", label: "Work", number: "+49 30 1234567" },
		{ id: "2", label: "Summer house", number: "+49 30 7654321" },
	],
	ssn: "123-45-6789",
	passportNumber: "C01X00T47",
	driversLicense: "D1234567",
	identityCardNumber: "L01X00T47",
	dateOfBirth: "31 January 1990",
	totpSecret: "JBSWY3DPEHPK3PXP",
	totpIssuer: "Example Bank",
	totpAccountName: "alice at the bank",
	totpAlgorithm: "SHA512",
	totpDigits: 8,
	totpPeriod: 60,
};

const show = (item: SharedItemPayload) =>
	render(
		<I18nProvider>
			<SharedItem item={item} from={null} until={null} opensOnce={false} />
		</I18nProvider>,
	).container;

test("the recipient sees everything that was shared", () => {
	const container = show(EVERYTHING);
	for (const button of screen.getAllByRole("button", { name: /^Show/ }))
		fireEvent.click(button);
	const shown = container.textContent ?? "";
	const { category, addresses, cardNumber, expiryDate, ...shared } = EVERYTHING;
	const leaves = (value: unknown, name = ""): string[] => {
		if (typeof value !== "object" || value === null)
			return name === "id" || name === "type" ? [] : [String(value)];
		return Object.entries(value).flatMap(([key, entry]) => leaves(entry, key));
	};
	// Nobody needs to read how an address begins. It is copied with it.
	for (const value of leaves(shared))
		expect(shown).toContain(value.replace("https://", ""));
	for (const { id, ...address } of addresses)
		for (const part of Object.values(address)) expect(shown).toContain(part);
	expect(shown).toContain(cardNumber);
	expect(shown).toContain("12 / 30");
});

test("a secret starts hidden and is shown on request", () => {
	const container = show({
		title: "Bank",
		category: "login",
		password: "secret password",
		customFields: [{ id: "1", label: "Pin", value: "4711", type: "password" }],
	});
	expect(container.textContent).not.toContain("4711");
	expect(container.textContent).not.toContain("secret password");
	fireEvent.click(screen.getByRole("button", { name: "Show Pin" }));
	expect(container.textContent).toContain("4711");
	fireEvent.click(screen.getByRole("button", { name: "Show" }));
	expect(container.textContent).toContain("secret password");
});

test("only websites can be opened", () => {
	show({
		title: "Links",
		category: "login",
		urls: [
			"https://example.com",
			"example.com/login",
			"javascript:alert(1)",
			"javascript://example.com/%0aalert(1)",
			"data:text/html,hello",
			"not a website",
		],
	});
	expect(
		screen.getAllByRole("link").map((link) => link.getAttribute("href")),
	).toEqual(["https://example.com", "https://example.com/login"]);
});
