import { m } from "@bittery/i18n/paraglide/messages";
import { formatExpiryDate } from "@bittery/shared/credit-card";
import { getDomainFromUrl } from "@bittery/shared/favicon";
import type { Item } from "./items-provider";

/** What a website, a server or a form asks for. */
export type StepName =
	| "address"
	| "username"
	| "password"
	| "code"
	| "number"
	| "expiry"
	| "cvv"
	| "note"
	| "postalAddress";

export interface Step {
	name: StepName;
	/** Absent for a changing code or a value requested on demand. */
	value: string | null;
	isSecret: boolean;
	/** The keys that copy it, the same as in other password managers. */
	keys?: string;
}

/** An address that no browser opens. */
export const isServerAddress = (host: string) =>
	/^(ftp|sftp|ssh|db)\./.test(host);

const step = (
	name: StepName,
	value: string | undefined,
	isSecret = false,
): Step[] => (value ? [{ name, value, isSecret }] : []);

/** In the order in which they are asked for. The first is what the main button copies. */
export function stepsOf(item: Item): Step[] {
	// A browser row describes available steps. It has no password, code or full card number.
	const listed =
		item.projection && "availableSteps" in item.projection
			? item.projection.availableSteps
			: undefined;
	if (Array.isArray(listed))
		return listed.map((name: StepName, index) => {
			const step = {
				name,
				value: name === "username" ? (item.username ?? null) : null,
				isSecret: !["address", "username", "expiry", "postalAddress"].includes(
					name,
				),
			};
			return { ...step, keys: keysOf(step, index) };
		});
	const code: Step[] = item.hasTotp
		? [{ name: "code", value: null, isSecret: true }]
		: [];
	const steps = ((): Step[] => {
		switch (item.category) {
			case "login": {
				const host = item.url ? getDomainFromUrl(item.url) : null;
				return [
					...step("address", host && isServerAddress(host) ? host : undefined),
					...step("username", item.username),
					...step("password", item.password, true),
					...code,
				];
			}
			case "credit-card":
				return [
					...step("number", item.cardNumber?.replace(/\s/g, ""), true),
					...step(
						"expiry",
						item.expiryDate && formatExpiryDate(item.expiryDate),
					),
					...step("cvv", item.cvv, true),
				];
			case "totp":
				return code;
			case "secure-note":
				return step("note", item.note, true);
			case "identity":
				return step("postalAddress", postalAddressOf(item));
		}
	})();
	return steps.map((each, index) => ({ ...each, keys: keysOf(each, index) }));
}

function keysOf({ name }: Step, index: number): string | undefined {
	if (index === 0) return "⌘C";
	if (name === "password" || name === "cvv") return "⇧⌘C";
	return name === "code" ? "⌥⌘C" : undefined;
}

export function stepLabel(name: StepName): string {
	switch (name) {
		case "address":
			return m.item_step_address();
		case "username":
			return m.item_step_username();
		case "password":
			return m.item_step_password();
		case "code":
			return m.item_step_code();
		case "number":
			return m.item_step_number();
		case "expiry":
			return m.item_step_expiry();
		case "cvv":
			return m.item_step_cvv();
		case "note":
			return m.item_step_note();
		case "postalAddress":
			return m.item_step_postal_address();
	}
}

export const fullName = (
	item: Pick<Item, "firstName" | "middleName" | "lastName">,
): string =>
	[item.firstName, item.middleName, item.lastName].filter(Boolean).join(" ");

/** An address as it stands on a letter. */
function postalAddressOf(item: Item): string | undefined {
	const address = item.addresses?.[0];
	if (!address) return undefined;
	return [
		fullName(item),
		address.street,
		[address.zip, address.city].filter(Boolean).join(" "),
		[address.state, address.country].filter(Boolean).join(", "),
	]
		.filter(Boolean)
		.join("\n");
}

/** Whose Item it is: a user name, the end of a card number. A secure note only says what it is. */
export function accountOf(item: Item): string {
	switch (item.category) {
		case "login":
			return item.username ?? "";
		case "credit-card":
			return item.cardNumber
				? m.item_card_ends_in({
						end: item.cardNumber.replace(/\D/g, "").slice(-4),
					})
				: "";
		case "totp":
			return item.totpAccountName || item.totpIssuer || "";
		case "identity": {
			const name = [item.firstName, item.lastName].filter(Boolean).join(" ");
			return name === item.title
				? item.email || item.addresses?.[0]?.city || ""
				: name;
		}
		case "secure-note":
			return m.item_secure_note();
	}
}

/** Whoever looks at the screen must not read a door code in a list. */
export const hideNumbers = (text: string): string =>
	text.replace(/\d{4,}/g, "••••");
