import {
	detectCardBrand,
	formatCardNumber,
	formatExpiryDate,
	parseExpiryDate,
	validateCardNumber,
} from "@bittery/shared/credit-card";
import type { Address, PhoneNumber } from "@bittery/shared/identity";
import {
	formatSecretForDisplay,
	isValidBase32,
	parseOtpAuthUri,
} from "@bittery/shared/totp";
import type {
	CustomField,
	DecryptedItemData,
	ItemCategory,
	PublicDecryptedItemData,
	TotpAlgorithm,
	TotpDigits,
} from "@bittery/shared/types";
import { storedBirthday, writtenBirthday } from "../birthday";
import { isWebsite } from "./naming";

const TEXTS = [
	"title",
	"url",
	"username",
	"password",
	"notes",
	"note",
	"cardholderName",
	"cardNumber",
	"expiryDate",
	"cvv",
	"pin",
	"billingAddress",
	"firstName",
	"middleName",
	"lastName",
	"email",
	"dateOfBirth",
	"ssn",
	"passportNumber",
	"driversLicense",
	"identityCardNumber",
	"totpSecret",
	"totpIssuer",
	"totpAccountName",
] as const;
export type TextName = (typeof TEXTS)[number];

/** A line that only stands in the form if somebody wants it. */
export type OptionalLine =
	| "notes"
	| "totpSecret"
	| "totpIssuer"
	| "codeSettings"
	| "tags"
	| "billingAddress"
	| "middleName"
	| "email"
	| "dateOfBirth"
	| "ssn"
	| "passportNumber"
	| "driversLicense"
	| "identityCardNumber";

export interface FileDraft {
	id: string;
	name: string;
	size: number;
	/** Only this Device has it until the form is saved. */
	file?: File;
}

/** What stands in the form. Numbers and addresses are as somebody reads them, not as they are stored. */
export interface Draft {
	category: ItemCategory;
	vaultId: string;
	text: Record<TextName, string>;
	code: { algorithm: TotpAlgorithm; digits: TotpDigits; period: number };
	websites: { id: string; url: string }[];
	phones: PhoneNumber[];
	addresses: Address[];
	fields: CustomField[];
	files: FileDraft[];
	tags: string[];
	lines: readonly OptionalLine[];
	/** The lines and entries that go when the form is saved. Until then somebody can bring them back. */
	removed: readonly string[];
}

type ItemData = Partial<PublicDecryptedItemData>;

const PLAIN_CODE: Draft["code"] = { algorithm: "SHA1", digits: 6, period: 30 };
/** What the form of a new identity asks for. Everything else can be added. */
const NEW_IDENTITY: OptionalLine[] = [
	"dateOfBirth",
	"email",
	"identityCardNumber",
];

/** How somebody reads what is stored, and how it is stored again. */
const shown: Partial<Record<TextName, (stored: string) => string>> = {
	url: (url) => url.replace(/^https:\/\/([^/]+)\/?$/, "$1"),
	cardNumber: (number) => formatCardNumber(number, detectCardBrand(number)),
	expiryDate: (date) => formatExpiryDate(date).replace("/", " / "),
	dateOfBirth: writtenBirthday,
	totpSecret: formatSecretForDisplay,
};
const stored: Partial<Record<TextName, (text: string) => string>> = {
	url: storedWebsite,
	cardNumber: (text) => text.replace(/\D/g, ""),
	expiryDate: (text) => text.replace(/\s/g, ""),
	dateOfBirth: (text) => storedBirthday(text) ?? text,
	totpSecret: (text) => text.replace(/\s/g, "").toUpperCase(),
	title: (text) => text.trim(),
};

/** Whatever opens a website, or fills something in there, looks for the whole address. */
function storedWebsite(text: string): string {
	const url = text.trim();
	return isWebsite(url) && !/^https?:\/\//.test(url) ? `https://${url}` : url;
}

const newId = () => crypto.randomUUID();
const newAddress = (): Address => ({
	id: newId(),
	street: "",
	city: "",
	state: "",
	zip: "",
	country: "",
});
const newPhone = (): PhoneNumber => ({
	id: newId(),
	label: "Mobile",
	number: "",
});

export function draftOf(
	category: ItemCategory,
	vaultId: string,
	data: ItemData = {},
	files: readonly { id: string; name?: string; fileSize: number }[] = [],
): Draft {
	const text = Object.fromEntries(
		TEXTS.map((name) => [
			name,
			(shown[name] ?? String)((data[name] as string | undefined) ?? ""),
		]),
	) as Draft["text"];
	const code = {
		algorithm: data.totpAlgorithm ?? PLAIN_CODE.algorithm,
		digits: data.totpDigits ?? PLAIN_CODE.digits,
		period: data.totpPeriod ?? PLAIN_CODE.period,
	};
	const isIdentity = category === "identity";
	const has = (name: OptionalLine) =>
		name === "tags"
			? Boolean(data.tags?.length)
			: name === "codeSettings"
				? JSON.stringify(code) !== JSON.stringify(PLAIN_CODE)
				: name === "totpIssuer"
					? hasOwnIssuer(category, text)
					: text[name] !== "";
	const optional: OptionalLine[] = [
		"notes",
		"totpSecret",
		"totpIssuer",
		"codeSettings",
		"tags",
		"billingAddress",
		"middleName",
		"email",
		"dateOfBirth",
		"ssn",
		"passportNumber",
		"driversLicense",
		"identityCardNumber",
	];
	return {
		category,
		vaultId,
		text,
		code,
		websites: (data.urls ?? []).map((url) => ({ id: newId(), url })),
		phones: data.phoneNumbers ?? [],
		addresses:
			isIdentity && !data.addresses?.length
				? [newAddress()]
				: (data.addresses ?? []),
		fields: data.customFields ?? [],
		files: files.map(({ id, name = "", fileSize }) => ({
			id,
			name,
			size: fileSize,
		})),
		tags: data.tags ?? [],
		lines: optional.filter(has),
		removed: [],
	};
}

export function newDraft(
	category: ItemCategory,
	vaultId: string,
	title = "",
): Draft {
	const draft = draftOf(category, vaultId, { title });
	return category === "identity"
		? { ...draft, lines: NEW_IDENTITY, phones: [newPhone()] }
		: draft;
}

/** Another kind keeps what every kind has. */
export function withCategory(draft: Draft, category: ItemCategory): Draft {
	const next = newDraft(category, draft.vaultId);
	const { title, notes } = draft.text;
	return {
		...next,
		text: { ...next.text, title, notes },
		tags: draft.tags,
		fields: draft.fields,
		files: draft.files,
		lines: [
			...next.lines,
			...draft.lines.filter((line) => line === "notes" || line === "tags"),
		],
	};
}

/** The lists of a form in which each entry can be added and taken away. */
export type ListName = "websites" | "phones" | "addresses" | "fields" | "files";

const isEmpty: {
	[Name in ListName]: (entry: Draft[Name][number]) => boolean;
} = {
	websites: ({ url }) => url.trim() === "",
	phones: ({ number }) => number.trim() === "",
	addresses: ({ id: _, ...parts }) => Object.values(parts).every((p) => !p),
	fields: ({ label, value }) => !label.trim() && value === "",
	files: () => false,
};

export const newEntry = {
	websites: () => ({ id: newId(), url: "" }),
	phones: newPhone,
	addresses: newAddress,
	text: (): CustomField => ({
		id: newId(),
		label: "",
		value: "",
		type: "text",
	}),
	secret: (): CustomField => ({
		id: newId(),
		label: "",
		value: "",
		type: "password",
	}),
	file: (file: File): FileDraft => ({
		id: newId(),
		name: file.name,
		size: file.size,
		file,
	}),
};

/** An entry with something in it only goes when the form is saved. An empty one is gone at once. */
export function removeEntry(draft: Draft, list: ListName, id: string): Draft {
	const entry = (draft[list] as { id: string }[]).find(
		(each) => each.id === id,
	);
	const isGone =
		!entry ||
		(isEmpty[list] as (entry: unknown) => boolean)(entry) ||
		"file" in entry;
	return isGone
		? {
				...draft,
				[list]: (draft[list] as { id: string }[]).filter(
					(each) => each.id !== id,
				),
			}
		: { ...draft, removed: [...draft.removed, id] };
}

export function removeLine(
	draft: Draft,
	line: Exclude<OptionalLine, "tags">,
): Draft {
	if (line !== "codeSettings" && draft.text[line] !== "")
		return { ...draft, removed: [...draft.removed, line] };
	return {
		...draft,
		code: line === "codeSettings" ? PLAIN_CODE : draft.code,
		lines: draft.lines.filter((each) => each !== line),
	};
}

export const bringBack = (draft: Draft, key: string): Draft => ({
	...draft,
	removed: draft.removed.filter((each) => each !== key),
});

/** Mostly the service is the name of the Item, and nobody has to read it twice. */
const hasOwnIssuer = (category: ItemCategory, text: Draft["text"]) =>
	category === "totp" &&
	text.totpIssuer !== "" &&
	text.totpIssuer !== text.title;

/** The text of a clipboard or a camera that sets up one-time codes, if it is one. */
export function withCodeSetup(draft: Draft, uri: string): Draft | null {
	try {
		const setup = parseOtpAuthUri(uri.trim());
		if (setup.type !== "totp") return null;
		const isPlain =
			(setup.algorithm ?? PLAIN_CODE.algorithm) === PLAIN_CODE.algorithm &&
			(setup.digits ?? PLAIN_CODE.digits) === PLAIN_CODE.digits &&
			(setup.period ?? PLAIN_CODE.period) === PLAIN_CODE.period;
		const text = {
			...draft.text,
			totpSecret: formatSecretForDisplay(setup.secret),
			totpIssuer: setup.issuer || draft.text.totpIssuer,
			totpAccountName: setup.accountName || draft.text.totpAccountName,
			title: draft.text.title || setup.issuer || setup.accountName || "",
		};
		const added: OptionalLine[] = [
			...(isPlain ? [] : (["codeSettings"] as const)),
			...(hasOwnIssuer(draft.category, text) ? (["totpIssuer"] as const) : []),
		];
		return {
			...draft,
			text,
			code: {
				algorithm: setup.algorithm ?? PLAIN_CODE.algorithm,
				digits: setup.digits ?? PLAIN_CODE.digits,
				period: setup.period ?? PLAIN_CODE.period,
			},
			lines: [...new Set([...draft.lines, ...added])],
		};
	} catch {
		return null;
	}
}

const LINES_OF: Record<ItemCategory, TextName[]> = {
	login: ["url", "username", "password", "notes"],
	"credit-card": [
		"cardNumber",
		"expiryDate",
		"cvv",
		"pin",
		"cardholderName",
		"billingAddress",
		"notes",
	],
	"secure-note": ["note"],
	identity: [
		"firstName",
		"middleName",
		"lastName",
		"email",
		"dateOfBirth",
		"ssn",
		"passportNumber",
		"driversLicense",
		"identityCardNumber",
		"notes",
	],
	totp: ["totpSecret", "totpAccountName", "totpIssuer", "notes"],
};

/**
 * What is saved. A line that somebody never filled in does not appear in what was there before, and a
 * line that they emptied stays empty.
 */
export function itemDataOf(
	draft: Draft,
	before: ItemData = {},
): DecryptedItemData {
	const { category, text, removed } = draft;
	const isRemoved = (key: string) => removed.includes(key);
	const textOf = (name: TextName): string | undefined => {
		if (isRemoved(name)) return undefined;
		const was = before[name] as string | undefined;
		// What nobody has touched stays exactly as it was, however it is written.
		if (was !== undefined && text[name] === (shown[name] ?? String)(was))
			return was;
		const value = (stored[name] ?? String)(text[name]);
		return value !== "" || was !== undefined ? value : undefined;
	};
	const listOf = <Name extends ListName>(
		name: Name,
	): Draft[Name] | undefined => {
		const left = (draft[name] as { id: string }[]).filter(
			(entry) =>
				!isRemoved(entry.id) &&
				!(isEmpty[name] as (entry: unknown) => boolean)(entry),
		);
		return left.length > 0 ? (left as Draft[Name]) : undefined;
	};

	const data: DecryptedItemData & Partial<Record<TextName, string>> = {
		title: textOf("title") ?? "",
		tags: draft.tags.length > 0 || before.tags ? draft.tags : undefined,
		customFields: listOf("fields"),
	};
	for (const name of LINES_OF[category])
		if (name !== "title") data[name] = textOf(name);
	if (category === "secure-note") data.note ??= "";
	if (category === "login")
		data.urls = listOf("websites")?.map(({ url }) => storedWebsite(url));
	if (category === "identity") {
		data.addresses = listOf("addresses");
		data.phoneNumbers = listOf("phones");
	}
	const hasCode =
		(category === "totp" || category === "login") &&
		text.totpSecret.trim() !== "" &&
		!isRemoved("totpSecret");
	if (category === "login" && (hasCode || before.totpSecret !== undefined)) {
		const of = (name: TextName) => (hasCode ? textOf(name) : undefined);
		// Without a word about it Core keeps the key, so an empty one takes it away.
		data.totpSecret = of("totpSecret") ?? "";
		data.totpIssuer = of("totpIssuer");
		data.totpAccountName = of("totpAccountName");
	}
	if (hasCode || before.totpSecret !== undefined) {
		data.totpAlgorithm = hasCode ? draft.code.algorithm : undefined;
		data.totpDigits = hasCode ? draft.code.digits : undefined;
		data.totpPeriod = hasCode ? draft.code.period : undefined;
	}
	return data;
}

/** What becomes of the files of an Item. They are stored one by one and not together with it. */
export interface FileChanges {
	added: { id: string; name: string; file: File }[];
	renamed: { id: string; name: string }[];
	removed: string[];
}

export function fileChangesOf(draft: Draft, start: Draft): FileChanges {
	const before = new Map(start.files.map((file) => [file.id, file.name]));
	const isRemoved = (id: string) => draft.removed.includes(id);
	const left = draft.files
		.filter(({ id }) => !isRemoved(id))
		.map(({ id, name, file }) => ({
			id,
			name: name.trim() || before.get(id) || file?.name || "",
			file,
		}));
	return {
		added: left.flatMap(({ id, name, file }) =>
			file ? [{ id, name, file }] : [],
		),
		renamed: left.flatMap(({ id, name, file }) =>
			!file && name !== before.get(id) ? [{ id, name }] : [],
		),
		removed: start.files.map(({ id }) => id).filter(isRemoved),
	};
}

/** Whether the Item itself is another one now. Its files and its Vault are not in it. */
export const isContentChanged = (
	draft: Draft,
	start: Draft,
	before: ItemData = {},
): boolean =>
	JSON.stringify(itemDataOf(draft, before)) !==
	JSON.stringify(itemDataOf(start, before));

/** Whether somebody would lose something. An empty line that they opened is nothing yet. */
export function isChanged(
	draft: Draft,
	start: Draft,
	before: ItemData = {},
): boolean {
	const { added, renamed, removed } = fileChangesOf(draft, start);
	return (
		draft.vaultId !== start.vaultId ||
		added.length + renamed.length + removed.length > 0 ||
		isContentChanged(draft, start, before)
	);
}

export type Problem =
	| "title"
	| "cardNumber"
	| "expiryDate"
	| "dateOfBirth"
	| "totpSecret"
	| "vault";

/** The first line that cannot be saved like this. What was imported and nobody has touched may stay. */
export function problemIn(draft: Draft, start: Draft | null): Problem | null {
	const { category, text, removed } = draft;
	const isNew = (name: TextName) => text[name] !== start?.text[name];
	if (!text.title.trim()) return "title";
	if (category === "credit-card") {
		if (isNew("cardNumber") && !validateCardNumber(text.cardNumber))
			return "cardNumber";
		if (isNew("expiryDate") && !parseExpiryDate(text.expiryDate))
			return "expiryDate";
	}
	if (
		category === "identity" &&
		isNew("dateOfBirth") &&
		text.dateOfBirth.trim() !== "" &&
		!removed.includes("dateOfBirth") &&
		!storedBirthday(text.dateOfBirth)
	)
		return "dateOfBirth";
	const needsKey =
		category === "totp" ||
		(category === "login" &&
			text.totpSecret.trim() !== "" &&
			!removed.includes("totpSecret"));
	if (needsKey && isNew("totpSecret") && !isValidBase32(text.totpSecret))
		return "totpSecret";
	return draft.vaultId ? null : "vault";
}
