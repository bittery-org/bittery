import type {
	ItemDraftField,
	PublicPasskey,
	TotpSetup,
} from "@bittery/client-runtime/client";
import {
	detectCardBrand,
	formatCardNumber,
	formatExpiryDate,
} from "@bittery/shared/credit-card";
import type { Address, PhoneNumber } from "@bittery/shared/identity";
import { formatSecretForDisplay } from "@bittery/shared/totp";
import type {
	CustomField,
	DecryptedItemData,
	ItemCategory,
	PublicDecryptedItemData,
	TotpAlgorithm,
	TotpDigits,
} from "@bittery/shared/types";
import { storedBirthday, writtenBirthday } from "../birthday";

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

export type PasskeyDraft = { id: string } & Pick<
	PublicPasskey,
	"rpId" | "rpName" | "userName"
>;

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
	/** They come from their websites. Here somebody can only take one away. */
	passkeys: PasskeyDraft[];
	files: FileDraft[];
	tags: string[];
	lines: readonly OptionalLine[];
	/** The lines and entries that go when the form is saved. Until then somebody can bring them back. */
	removed: readonly string[];
}

type ItemData = Partial<PublicDecryptedItemData>;

const PLAIN_CODE: Draft["code"] = { algorithm: "SHA1", digits: 6, period: 30 };
const isPlainCode = ({ algorithm, digits, period }: Draft["code"]) =>
	algorithm === PLAIN_CODE.algorithm &&
	digits === PLAIN_CODE.digits &&
	period === PLAIN_CODE.period;
/** What the form of a new identity asks for. Everything else can be added. */
const NEW_IDENTITY: OptionalLine[] = [
	"dateOfBirth",
	"email",
	"identityCardNumber",
];

/** How somebody reads what is stored. Core knows that it says the same. */
const shown: Partial<Record<TextName, (stored: string) => string>> = {
	url: (url) => url.replace(/^https:\/\/([^/]+)\/?$/, "$1"),
	cardNumber: (number) => formatCardNumber(number, detectCardBrand(number)),
	expiryDate: (date) => formatExpiryDate(date).replace("/", " / "),
	dateOfBirth: writtenBirthday,
	totpSecret: formatSecretForDisplay,
};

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
	const tags = data.tags ?? [];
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
		passkeys: (data.passkeys ?? []).map(
			({ credentialId, rpId, rpName, userName }) => ({
				id: credentialId,
				rpId,
				rpName,
				userName,
			}),
		),
		files: files.map(({ id, name = "", fileSize }) => ({
			id,
			name,
			size: fileSize,
		})),
		tags,
		lines: filledLines({ category, text, code, tags }),
		removed: [],
	};
}

const OPTIONAL: OptionalLine[] = [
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

const filledLines = ({
	category,
	text,
	code,
	tags,
}: Pick<Draft, "category" | "text" | "code" | "tags">): OptionalLine[] =>
	OPTIONAL.filter((name) =>
		name === "tags"
			? tags.length > 0
			: name === "codeSettings"
				? !isPlainCode(code)
				: name === "totpIssuer"
					? hasOwnIssuer(category, text)
					: text[name] !== "",
	);

/** It has the lines of every kind, because somebody may still choose another one. */
export const newDraft = (
	category: ItemCategory,
	vaultId: string,
	title = "",
): Draft => ({
	...draftOf(category, vaultId, { title }),
	lines: NEW_IDENTITY,
	phones: [newPhone()],
	addresses: [newAddress()],
});

/**
 * Another kind of the same new Item. Everything stays in the draft, so whoever comes back finds it
 * again. A note is one long line, and it is the remark of every other kind.
 */
export function withCategory(draft: Draft, category: ItemCategory): Draft {
	const { note, notes } = draft.text;
	const remark = draft.category === "secure-note" ? note : notes;
	const next = {
		...draft,
		category,
		text: { ...draft.text, note: remark, notes: remark },
		removed: draft.removed.filter((key) => key !== "notes"),
	};
	return {
		...next,
		lines: [...new Set([...draft.lines, ...filledLines(next)])],
	};
}

/** The lists of a form in which each entry can be added and taken away. */
export type ListName =
	"websites" | "phones" | "addresses" | "fields" | "passkeys" | "files";

const isEmpty: {
	[Name in ListName]: (entry: Draft[Name][number]) => boolean;
} = {
	websites: ({ url }) => url.trim() === "",
	phones: ({ number }) => number.trim() === "",
	addresses: ({ id: _, ...parts }) => Object.values(parts).every((p) => !p),
	fields: ({ label, value }) => !label.trim() && value === "",
	passkeys: () => false,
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

/** What a link for an authenticator says goes into the lines that it is about. */
export function withCodeSetup(draft: Draft, setup: TotpSetup): Draft {
	const { algorithm, digits, period } = setup;
	const code = { algorithm, digits, period };
	const text = {
		...draft.text,
		totpSecret: formatSecretForDisplay(setup.secret),
		totpIssuer: setup.issuer || draft.text.totpIssuer,
		totpAccountName: setup.accountName || draft.text.totpAccountName,
		title: draft.text.title || setup.issuer || setup.accountName || "",
	};
	const added: OptionalLine[] = [
		...(isPlainCode(code) ? [] : (["codeSettings"] as const)),
		...(hasOwnIssuer(draft.category, text) ? (["totpIssuer"] as const) : []),
	];
	return {
		...draft,
		text,
		code,
		lines: [...new Set([...draft.lines, ...added])],
	};
}

const LINES_OF: Record<ItemCategory, Exclude<TextName, "title">[]> = {
	login: [
		"url",
		"username",
		"password",
		"totpIssuer",
		"totpAccountName",
		"notes",
	],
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
	totp: ["totpAccountName", "totpIssuer", "notes"],
};

const hasCode = (category: ItemCategory) =>
	category === "login" || category === "totp";

/** Whether somebody has written something that has no place in this kind and would not be saved. */
export function hasLeftover(draft: Draft, start: Draft): boolean {
	const { category, text, removed } = draft;
	const lines: TextName[] = [...LINES_OF[category], "title", "note", "notes"];
	if (hasCode(category)) lines.push("totpSecret");
	const isLeft = TEXTS.some(
		(name) =>
			!lines.includes(name) &&
			text[name].trim() !== "" &&
			text[name] !== start.text[name] &&
			!removed.includes(name),
	);
	const isFilled = (name: "websites" | "phones" | "addresses") =>
		(draft[name] as { id: string }[]).some(
			(entry) =>
				!removed.includes(entry.id) &&
				!(isEmpty[name] as (entry: unknown) => boolean)(entry),
		);
	return (
		isLeft ||
		(category !== "login" && isFilled("websites")) ||
		(category !== "identity" && (isFilled("phones") || isFilled("addresses")))
	);
}

/** What goes to Core, which brings it into the form in which it is stored. `before` is the Item as it was. */
export function itemDataOf(
	draft: Draft,
	before: ItemData = {},
): DecryptedItemData {
	const { category, text, code } = draft;
	const isLeft = (key: string) => !draft.removed.includes(key);
	const left = <Entry extends { id: string }>(entries: Entry[]): Entry[] =>
		entries.filter(({ id }) => isLeft(id));
	const data: DecryptedItemData & Partial<Record<TextName, string>> = {
		title: text.title,
		tags: draft.tags,
		customFields: left(draft.fields),
	};
	// What goes is named too, because the change is laid over the Item as it was.
	for (const name of LINES_OF[category])
		data[name] = isLeft(name) ? text[name] : undefined;
	if (category === "identity") {
		data.dateOfBirth &&= birthdayOf(text.dateOfBirth, before.dateOfBirth);
		data.addresses = left(draft.addresses);
		data.phoneNumbers = left(draft.phones);
	}
	if (category === "login")
		data.urls = left(draft.websites).map((it) => it.url);
	if (hasCode(category)) {
		const key = isLeft("totpSecret") ? text.totpSecret : "";
		// Without a word about it Core keeps the key, and an empty one takes it away.
		data.totpSecret =
			key === "" && before.totpSecret === undefined ? undefined : key;
		// What stands for the usual ones is not written down.
		const settingOf = <Value>(now: Value, usual: Value, was?: Value) =>
			now === (was ?? usual) ? was : now;
		data.totpAlgorithm = settingOf(
			code.algorithm,
			PLAIN_CODE.algorithm,
			before.totpAlgorithm,
		);
		data.totpDigits = settingOf(
			code.digits,
			PLAIN_CODE.digits,
			before.totpDigits,
		);
		data.totpPeriod = settingOf(
			code.period,
			PLAIN_CODE.period,
			before.totpPeriod,
		);
	}
	return data;
}

/** Core does not know in which order the language of the app writes a date. */
const birthdayOf = (text: string, was: string | undefined): string =>
	was !== undefined && text === writtenBirthday(was)
		? was
		: (storedBirthday(text) ?? text);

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

/** The passkeys that go when the form is saved. */
export const removedPasskeysOf = ({ passkeys, removed }: Draft): string[] =>
	passkeys.map(({ id }) => id).filter((id) => removed.includes(id));

/** Whether the Item itself is another one now. Its files and its Vault are not in it. */
export function isContentChanged(
	draft: Draft,
	start: Draft,
	before: ItemData = {},
): boolean {
	/** An empty line that somebody has only opened is nothing yet. */
	const filled = <Name extends Exclude<ListName, "files" | "passkeys">>(
		name: Name,
	): Draft[Name] => {
		const known = new Set(
			(start[name] as { id: string }[]).map(({ id }) => id),
		);
		return (draft[name] as { id: string }[]).filter(
			(entry) =>
				known.has(entry.id) ||
				!(isEmpty[name] as (entry: unknown) => boolean)(entry),
		) as Draft[Name];
	};
	const written: Draft = {
		...draft,
		websites: filled("websites"),
		phones: filled("phones"),
		addresses: filled("addresses"),
		fields: filled("fields"),
	};
	return (
		removedPasskeysOf(draft).length > 0 ||
		JSON.stringify(itemDataOf(written, before)) !==
			JSON.stringify(itemDataOf(start, before))
	);
}

/** Whether somebody would lose something. */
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

/** Core says which line cannot be saved like this. Only the form knows that nobody chose a Vault. */
export type Problem = ItemDraftField | "vault";
