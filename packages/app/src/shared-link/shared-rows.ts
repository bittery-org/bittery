import type { useI18n } from "@bittery/i18n/react";
import { formatExpiryDate } from "@bittery/shared/credit-card";
import type { SharedItemPayload } from "@bittery/shared/types";
import { birthdayWord } from "../items/birthday";
import { phoneLabel } from "../items/phone-label";
import { fullName } from "../items/steps";

type Messages = ReturnType<typeof useI18n>["m"];

export interface Row {
	label: string;
	value: string;
	/** A secret starts hidden, a link can be opened, and a text can have several lines. */
	kind?: "secret" | "link" | "text";
	/** What is copied, if it is not what stands there. */
	copies?: string;
	/** What somebody has to know before they use it. */
	hint?: string;
	/** All there is, so nobody needs to read what it is called. */
	isAlone?: boolean;
}

/** The sheet shows them above the rows. */
type Heading = "title" | "category";

const DEFAULT_CODE = { algorithm: "SHA1", digits: 6, period: 30 };

/** What everybody knows about an address needs no room. Copied is all of it. */
const website = (value: string, m: Messages): Row => ({
	label: m.item_value_website(),
	value: value.replace(/^https?:\/\//i, "").replace(/\/$/, ""),
	copies: value,
	kind: "link",
});

/** With an address the name stands above it, as on a letter. */
const nameRow = (item: SharedItemPayload, m: Messages): Row[] =>
	item.addresses?.length
		? []
		: [{ label: m.item_value_name(), value: fullName(item) }];

/**
 * How each shared field is shown, in the order of the sheet. Whoever shares an Item believes that all of
 * it arrives, so a field without an entry fails the type check.
 */
const ROWS: {
	[Name in Exclude<keyof SharedItemPayload, Heading>]-?: (
		value: NonNullable<SharedItemPayload[Name]>,
		m: Messages,
		item: SharedItemPayload,
	) => Row | Row[];
} = {
	username: (value, m) => ({ label: m.item_step_username(), value }),
	password: (value, m) => ({
		label: m.item_step_password(),
		value,
		kind: "secret",
	}),
	url: (value, m) => website(value, m),
	urls: (urls, m) => urls.map((value) => website(value, m)),
	cardNumber: (value, m) => ({
		label: m.item_step_number(),
		value,
		copies: value.replace(/\s/g, ""),
		kind: "secret",
	}),
	expiryDate: (value, m) => ({
		label: m.item_step_expiry(),
		value: formatExpiryDate(value).replace("/", " / "),
		copies: formatExpiryDate(value),
	}),
	cvv: (value, m) => ({ label: m.item_step_cvv(), value, kind: "secret" }),
	pin: (value, m) => ({
		label: m.vaults_detail_items_detail_credit_card_field_pin(),
		value,
		kind: "secret",
	}),
	cardholderName: (value, m) => ({ label: m.form_holder(), value }),
	billingAddress: (value, m) => ({
		label: m.item_value_billing_address(),
		value,
		kind: "text",
	}),
	firstName: (_, m, item) => nameRow(item, m),
	middleName: (_, m, item) => (item.firstName ? [] : nameRow(item, m)),
	lastName: (_, m, item) =>
		item.firstName || item.middleName ? [] : nameRow(item, m),
	addresses: (addresses, m, item) =>
		addresses.map((address, at) => ({
			label: m.item_step_postal_address(),
			value: [
				at === 0 && fullName(item),
				address.street,
				[address.zip, address.city].filter(Boolean).join(" "),
				[address.state, address.country].filter(Boolean).join(", "),
			]
				.filter(Boolean)
				.join("\n"),
			kind: "text",
		})),
	dateOfBirth: (value, m) => ({
		label: m.item_value_birthday(),
		value: birthdayWord(value),
	}),
	phoneNumbers: (numbers) =>
		numbers.map(({ label, number }) => ({
			label: phoneLabel(label),
			value: number,
		})),
	email: (value, m) => ({ label: m.item_value_email(), value }),
	ssn: (value, m) => ({
		label: m.vaults_detail_items_form_identity_field_social_security_number(),
		value,
		kind: "secret",
	}),
	identityCardNumber: (value, m) => ({
		label: m.vaults_detail_items_form_identity_field_identity_card_number(),
		value,
		kind: "secret",
	}),
	passportNumber: (value, m) => ({
		label: m.vaults_detail_items_form_identity_field_passport_number(),
		value,
		kind: "secret",
	}),
	driversLicense: (value, m) => ({
		label: m.vaults_detail_items_form_identity_field_drivers_license(),
		value,
		kind: "secret",
	}),
	totpIssuer: (value, m, item) =>
		value === item.title
			? []
			: { label: m.vaults_detail_items_form_totp_field_service(), value },
	totpAccountName: (value, m) => ({ label: m.item_step_username(), value }),
	// The code itself runs above. This is for whoever wants it in an app of their own.
	totpSecret: (value, m) => ({
		label: m.share_page_code_key(),
		value,
		kind: "secret",
		hint: m.share_code_key_why(),
	}),
	totpAlgorithm: (value, m) =>
		value === DEFAULT_CODE.algorithm
			? []
			: { label: m.vaults_detail_items_totp_settings_field_algorithm(), value },
	totpDigits: (value, m) =>
		value === DEFAULT_CODE.digits
			? []
			: {
					label: m.vaults_detail_items_totp_settings_field_digits(),
					value: String(value),
				},
	totpPeriod: (value, m) =>
		value === DEFAULT_CODE.period
			? []
			: {
					label: m.vaults_detail_items_totp_settings_field_period(),
					value: `${value} s`,
				},
	customFields: (fields, m) =>
		fields.map(({ label, value, type }) => ({
			label: label || m.vaults_detail_items_form_login_section_custom_fields(),
			value,
			kind:
				type === "password" ? "secret" : type === "url" ? "link" : undefined,
		})),
	note: (value, m) => ({
		label: m.item_step_note(),
		value,
		kind: "text",
		isAlone: true,
	}),
	notes: (value, m) => ({ label: m.item_step_note(), value, kind: "text" }),
};

/** What a link can contain, apart from the heading. */
export const SHARED_FIELDS = Object.keys(ROWS) as (keyof typeof ROWS)[];

export type Main = "password" | "cardNumber" | "code" | null;

/** What somebody came for. It stands large, with a button of its own. */
export function mainOf(item: SharedItemPayload): Main {
	if (item.password) return "password";
	if (item.cardNumber) return "cardNumber";
	return item.category === "totp" && item.totpSecret ? "code" : null;
}

export function rowsOf(
	item: SharedItemPayload,
	main: Main,
	m: Messages,
): Row[] {
	return SHARED_FIELDS.filter((name) => name !== main)
		.flatMap((name) => {
			const value = item[name];
			// The table pairs each name with its own type, which TypeScript cannot follow through a loop.
			const show = ROWS[name] as (
				value: unknown,
				m: Messages,
				item: SharedItemPayload,
			) => Row | Row[];
			return value === undefined || value === null ? [] : show(value, m, item);
		})
		.filter(({ value }) => value !== "");
}
