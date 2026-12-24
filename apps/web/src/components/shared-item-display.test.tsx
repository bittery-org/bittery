import { afterEach, expect, mock, test } from "bun:test";
import type { SharedItemPayload } from "@bittery/shared/types";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";

mock.module("@/providers/i18n-provider", () => ({
	useI18n: () => ({
		m: new Proxy({}, { get: (_target, key) => () => String(key) }),
	}),
}));
const { SharedItemDisplay } = await import("./shared-item-display");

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
	dateOfBirth: "1990-01-31",
	totpSecret: "JBSWY3DPEHPK3PXP",
	totpIssuer: "Example Bank",
	totpAccountName: "alice at the bank",
	totpAlgorithm: "SHA512",
	totpDigits: 8,
	totpPeriod: 60,
};

const shownValues = (container: HTMLElement) =>
	[
		...[...container.querySelectorAll("input")].map((input) => input.value),
		...[...container.querySelectorAll("pre")].map((text) => text.textContent),
	].join("|");

test("the recipient sees everything that was shared", () => {
	const { container } = render(<SharedItemDisplay item={EVERYTHING} />);
	const shown = shownValues(container);
	const { title, category, ...shared } = EVERYTHING;
	const leaves = (value: unknown, name = ""): string[] => {
		if (typeof value !== "object" || value === null)
			return name === "id" || name === "type" || name === "label"
				? []
				: [String(value)];
		return Object.entries(value).flatMap(([key, entry]) => leaves(entry, key));
	};
	for (const value of leaves(shared)) expect(shown).toContain(value);
	for (const label of ["Pin", "Branch", "Help", "Contact", "Summer house"])
		expect(screen.getByLabelText(label)).toBeTruthy();
});

test("a secret starts hidden and is shown on request", () => {
	render(
		<SharedItemDisplay
			item={{ title: "Passport", category: "identity", passportNumber: "C01X" }}
		/>,
	);
	const label = "vaults_detail_items_form_identity_field_passport_number";
	const field = screen.getByLabelText<HTMLInputElement>(label);
	expect(field.type).toBe("password");
	fireEvent.click(
		screen.getByRole("button", {
			name: "vaults_detail_items_detail_action_show_field",
		}),
	);
	expect(field.type).toBe("text");
});

test("only websites can be opened", () => {
	const urls = [
		"https://example.com",
		"example.com/login",
		"javascript:alert(1)",
		"javascript://example.com/%0aalert(1)",
		"data:text/html,hello",
		"not a website",
	];
	render(
		<SharedItemDisplay item={{ title: "Links", category: "login", urls }} />,
	);
	const opened: string[] = [];
	window.open = (url) => {
		opened.push(String(url));
		return null;
	};
	for (const button of screen.getAllByRole("button", {
		name: "vaults_detail_items_detail_action_open_field",
	}))
		fireEvent.click(button);
	expect(opened).toEqual(["https://example.com", "https://example.com/login"]);
});
