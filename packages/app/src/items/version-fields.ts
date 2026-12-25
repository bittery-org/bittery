import { formatNumber } from "@bittery/i18n/format/browser";
import { m } from "@bittery/i18n/paraglide/messages";
import { formatAddress } from "@bittery/shared/identity";
import { birthdayWord } from "./birthday";
import type { Item } from "./items-provider";
import { phoneLabel } from "./phone-label";

type OwnVersion = NonNullable<Item["ownVersion"]>;
type Version = Partial<Item> | OwnVersion;

/** One thing that the two versions say differently. */
export interface DifferingField {
	name: string;
	label: string;
	/** What each version says, or `null` where it says nothing. */
	own: string | null;
	theirs: string | null;
	isSecret: boolean;
}

interface Field {
	label: () => string;
	/** What it says, or nothing. */
	read: (version: Version) => string | undefined;
	isSecret?: boolean;
}

const lines = (values: readonly (string | undefined)[] | undefined) =>
	values?.filter(Boolean).join("\n");
const text = (
	name: keyof Version,
	label: () => string,
	isSecret = false,
): Field => ({
	label,
	isSecret,
	read: (version) => {
		const value: unknown = version[name];
		return value == null ? undefined : String(value);
	},
});

/** By the names that Core gives, in the order of an open Item. */
const FIELDS: Readonly<Record<string, Field>> = {
	title: text("title", () => m.item_value_entry_name()),
	username: text("username", () => m.item_step_username()),
	password: text("password", () => m.item_step_password(), true),
	totpSecret: {
		label: () => m.form_code_key(),
		// The key itself is in no list, so only that there is one can be said.
		read: ({ hasTotp }) => (hasTotp ? m.version_has_key() : undefined),
	},
	totpAccountName: text("totpAccountName", () => m.item_value_account()),
	totpIssuer: text("totpIssuer", () => m.item_value_issuer()),
	totpDigits: text("totpDigits", () => m.form_code_digits_label()),
	totpAlgorithm: text("totpAlgorithm", () => m.form_code_algorithm()),
	totpPeriod: text("totpPeriod", () => m.form_code_period()),
	url: text("url", () => m.item_value_website()),
	urls: {
		label: () => m.item_value_websites(),
		read: ({ urls }) => lines(urls),
	},
	cardNumber: text("cardNumber", () => m.item_step_number(), true),
	expiryDate: text("expiryDate", () => m.item_step_expiry()),
	cvv: text("cvv", () => m.item_step_cvv(), true),
	pin: text("pin", () => m.item_value_pin(), true),
	cardholderName: text("cardholderName", () => m.item_value_holder()),
	billingAddress: text("billingAddress", () => m.item_value_billing_address()),
	firstName: text("firstName", () => m.form_first_name()),
	middleName: text("middleName", () => m.form_middle_name()),
	lastName: text("lastName", () => m.form_last_name()),
	dateOfBirth: {
		label: () => m.item_value_birthday(),
		read: ({ dateOfBirth }) => dateOfBirth && birthdayWord(dateOfBirth),
	},
	email: text("email", () => m.item_value_email()),
	phoneNumbers: {
		label: () => m.item_value_phone(),
		read: ({ phoneNumbers }) =>
			lines(
				phoneNumbers?.map(({ label, number }) =>
					[phoneLabel(label), number].filter(Boolean).join(": "),
				),
			),
	},
	addresses: {
		label: () => m.item_step_postal_address(),
		read: ({ addresses }) => addresses?.map(formatAddress).join("\n\n"),
	},
	ssn: text("ssn", () => m.item_value_ssn(), true),
	identityCardNumber: text(
		"identityCardNumber",
		() => m.item_value_id_card(),
		true,
	),
	passportNumber: text("passportNumber", () => m.item_value_passport(), true),
	driversLicense: text("driversLicense", () => m.item_value_license(), true),
	note: text("note", () => m.item_value_note(), true),
	notes: text("notes", () => m.item_value_note(), true),
	customFields: {
		label: () => m.version_own_fields(),
		isSecret: true,
		read: ({ customFields }) =>
			lines(customFields?.map(({ label, value }) => `${label}: ${value}`)),
	},
	tags: { label: () => m.tags(), read: ({ tags }) => tags?.join(", ") },
};

/** Only what differs is a question. A field that this app does not know is named, but not shown. */
export function differingFields(item: Item): DifferingField[] {
	const { ownVersion } = item;
	if (!ownVersion) return [];
	const known = Object.keys(FIELDS);
	const place = (name: string) =>
		known.includes(name) ? known.indexOf(name) : known.length;
	return [...ownVersion.differs]
		.sort((a, b) => place(a) - place(b))
		.map((name) => {
			const field = FIELDS[name];
			const say = (version: Version) =>
				(field ? field.read(version) : undefined) || null;
			const own = say(ownVersion);
			const theirs = say(item);
			const isUnseen = own === theirs;
			return {
				name,
				label: field?.label() ?? name,
				own: isUnseen ? m.version_own_differs() : own,
				theirs: isUnseen ? m.version_theirs_differs() : theirs,
				isSecret: !isUnseen && field?.isSecret === true,
			};
		});
}

const MINUTE = 60_000;
const UNITS = [
	["day", 24 * 60 * MINUTE],
	["hour", 60 * MINUTE],
	["minute", MINUTE],
] as const;

/** "2 minutes before you". A Device that was offline sends its change later than somebody made it. */
export function distanceWord({
	updatedAt,
	ownVersion,
}: Pick<Item, "updatedAt" | "ownVersion">): string {
	const lead = Date.parse(ownVersion?.changedAt ?? "") - Date.parse(updatedAt);
	const [unit, length] =
		UNITS.find(([, length]) => Math.abs(lead) >= length) ?? [];
	if (!unit || !length) return m.version_same_time();
	const time = formatNumber(Math.round(Math.abs(lead) / length), {
		style: "unit",
		unit,
		unitDisplay: "long",
	});
	return lead > 0 ? m.version_before({ time }) : m.version_after({ time });
}
