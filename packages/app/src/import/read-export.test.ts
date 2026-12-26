import { expect, test } from "bun:test";
import { m } from "@bittery/i18n/paraglide/messages";
import type { SharedItemPayload } from "@bittery/shared/types";
import JSZip from "jszip";
import { draftOf, itemDataOf } from "../items/entry/draft";
import { mergeRuntimeItemDraft } from "../runtime/use-runtime-item-mutations";
import { rowsOf } from "../shared-link/shared-rows";
import type { ImportProviderId } from "./formats";
import { warningText } from "./import-texts";
import { readExport } from "./read-export";

/** Spaces can belong to a password, and nobody but its owner knows. */
const VALUE = "  Margerite, 27!  ";
const KEY = "AAAAAAAAAAAAAAAA";
const OTHER_KEY = "BBBBBBBBBBBBBBBB";
const linkOf = (key: string) => `otpauth://totp/Shop?secret=${key}`;

async function read(
	provider: ImportProviderId,
	name: string,
	content: BlobPart,
) {
	const { vaults, warnings } = await readExport(
		new File([content], name),
		provider,
	);
	return {
		vaults: vaults.map((vault) => vault.name),
		items: vaults.flatMap(({ items }) => items.map(({ draft }) => draft)),
		warnings: warnings.map(({ code }) => code),
	};
}
const zipped = (name: string, content: object) =>
	new JSZip()
		.file(name, JSON.stringify(content))
		.generateAsync({ type: "arraybuffer" });

/** An export of 1Password with one Item. Its own fields stand in a section. */
async function read1Password(
	categoryUuid: string,
	details: object,
	own: Record<string, object> = {},
) {
	const fields = Object.entries(own).map(([title, value]) => ({
		title,
		id: title,
		value,
	}));
	const items = [
		{
			uuid: "it",
			categoryUuid,
			overview: { title: "Shop", tags: ["Garden", " "] },
			details: { sections: [{ title: "More", fields }], ...details },
		},
	];
	const vaults = [{ attrs: { uuid: "v", name: "Home" }, items }];
	const found = await read(
		"1password-1pux",
		"export.1pux",
		await zipped("export.data", { accounts: [{ vaults }] }),
	);
	const [item] = found.items;
	const { customFields = [], tags, ...data } = item?.data ?? { title: "" };
	expect(tags).toEqual(["Garden"]);
	return {
		category: item?.category,
		data: data as Record<string, unknown>,
		own: Object.fromEntries(
			customFields.map(({ label, value, type }) => [label, [value, type]]),
		),
		warnings: found.warnings,
	};
}
const login = (username: string, password: string) => ({
	loginFields: [
		{ designation: "username", value: username },
		{ designation: "password", value: password },
	],
});

const csvCell = (text: string) => `"${text.replaceAll('"', '""')}"`;
const csv = (header: string, ...cells: string[]) =>
	`${header}\n${cells.map(csvCell).join(",")}`;
const BITWARDEN =
	"folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp";
const KEEPASSXC =
	"Group,Title,Username,Password,URL,Notes,TOTP,Icon,Last Modified,Created";

const bitwardenJson = (item: object) =>
	read(
		"bitwarden",
		"export.json",
		JSON.stringify({
			folders: [],
			items: [{ id: "it", name: "Shop", ...item }],
		}),
	);

const LOGIN = { username: VALUE, password: VALUE };
const files: [string, () => ReturnType<typeof read>][] = [
	[
		"Chrome",
		() =>
			read(
				"chrome",
				"a.csv",
				csv("name,url,username,password,note", "Shop", "", VALUE, VALUE, VALUE),
			),
	],
	[
		"KeePassXC",
		() =>
			read(
				"keepassxc",
				"a.csv",
				csv(KEEPASSXC, "Root", "Shop", VALUE, VALUE, "", VALUE, "", "", "", ""),
			),
	],
	[
		"the CSV of Bitwarden",
		() =>
			read(
				"bitwarden",
				"a.csv",
				csv(
					BITWARDEN,
					"",
					"",
					"login",
					"Shop",
					VALUE,
					"",
					"0",
					"",
					VALUE,
					VALUE,
					"",
				),
			),
	],
	[
		"the JSON of Bitwarden",
		() => bitwardenJson({ type: 1, notes: VALUE, login: LOGIN }),
	],
];
for (const [name, readIt] of files)
	test(`${name}: what stands in the file comes along as it is`, async () => {
		const { items, warnings } = await readIt();
		expect(items).toEqual([
			{ category: "login", data: { title: "Shop", ...LOGIN, notes: VALUE } },
		]);
		expect(warnings).toEqual([]);
	});

test("Firefox: what stands in the file comes along as it is", async () => {
	const header =
		"url,username,password,httpRealm,formActionOrigin,guid,timeCreated,timeLastUsed,timePasswordChanged";
	const row = csv(
		header,
		"https://shop.example.test",
		VALUE,
		VALUE,
		"",
		"",
		"",
		"",
		"",
		"",
	);
	const { items } = await read("firefox", "a.csv", row);
	expect(items[0]?.data).toMatchObject(LOGIN);
});

test("Bitwarden: the values of cards and identities come along as they are", async () => {
	const card = await bitwardenJson({
		type: 3,
		card: { cardholderName: VALUE, number: VALUE, code: VALUE },
	});
	expect(card.items[0]?.data).toMatchObject({
		cardholderName: VALUE,
		cardNumber: VALUE,
		cvv: VALUE,
	});
	const identity = await bitwardenJson({
		type: 4,
		identity: { ssn: VALUE, company: VALUE, city: VALUE },
	});
	expect(identity.items[0]?.data).toMatchObject({
		ssn: VALUE,
		addresses: [{ city: VALUE }],
		customFields: [{ label: "Company", value: VALUE }],
	});
});

test("Bitwarden: its CSV does not say which own fields were hidden, so all of them are", async () => {
	const fields = "PIN: 0815 \nRecovery: one\nhttps://two:\nPlace: a: b";
	const { items } = await read(
		"bitwarden",
		"a.csv",
		csv(BITWARDEN, "", "", "login", "Shop", "", fields, "0", "", "", "", ""),
	);
	expect(
		items[0]?.data.customFields?.map(({ label, value, type }) => [
			label,
			value,
			type,
		]),
	).toEqual([
		["PIN", "0815 ", "password"],
		["Recovery", "one\nhttps://two:", "password"],
		["Place", "a: b", "password"],
	]);
});

test("the key of a code that Bittery cannot make stays with the Item", async () => {
	const steam = "steam://ABCDEFGH";
	const found = [
		await bitwardenJson({ type: 1, login: { totp: steam } }),
		await read(
			"bitwarden",
			"a.csv",
			csv(BITWARDEN, "", "", "login", "Shop", "", "", "0", "", "", "", steam),
		),
		await read(
			"keepassxc",
			"a.csv",
			csv(KEEPASSXC, "Root", "Shop", "", "", "", "", steam, "", "", ""),
		),
	];
	for (const { items, warnings } of found) {
		expect(items[0]?.data.customFields).toEqual([
			expect.objectContaining({ value: steam, type: "password" }),
		]);
		expect(warnings).toEqual(["totp-kept-in-field"]);
	}
});

test("1Password: what stands in the file comes along as it is", async () => {
	const { data, own } = await read1Password(
		"001",
		{ ...login(VALUE, VALUE), notesPlain: VALUE },
		{ Place: { string: VALUE } },
	);
	expect(data).toMatchObject({ ...LOGIN, notes: VALUE });
	expect(own).toEqual({ Place: [VALUE, "text"] });
});

test("1Password: a field that was hidden stays hidden, and none takes an open place", async () => {
	const { data, own } = await read1Password(
		"001",
		{ ...login("ada", "Example-1") },
		{
			"Zweites Kennwort": { concealed: VALUE },
			"Login PIN": { concealed: "12" },
			"Verify password": { concealed: "another" },
			Website: { concealed: "secret.example.test" },
		},
	);
	expect(data).toEqual({
		title: "Shop",
		username: "ada",
		password: "Example-1",
	});
	expect(own).toEqual({
		"Zweites Kennwort": [VALUE, "password"],
		"Login PIN": ["12", "password"],
		"Verify password": ["another", "password"],
		Website: ["secret.example.test", "password"],
	});
	const without = await read1Password(
		"001",
		{},
		{ "Login PIN": { concealed: "12" } },
	);
	expect(without.data).toEqual({ title: "Shop" });
});

test("1Password: a login has one code, and the key of every other one stays hidden with it", async () => {
	const codes = {
		One: { totp: linkOf(KEY) },
		Two: { totp: linkOf(OTHER_KEY) },
	};
	const two = await read1Password("001", login("ada", "Example-1"), codes);
	expect(two.data).toMatchObject({ totpSecret: KEY });
	expect(two.own).toEqual({ Two: [linkOf(OTHER_KEY), "password"] });
	expect(two.warnings).toEqual(["totp-kept-in-field"]);
	// A note, a card and an identity show no code.
	for (const category of ["002", "003", "004"]) {
		const { data, own } = await read1Password(category, {}, codes);
		expect(data.totpSecret).toBeUndefined();
		expect(Object.keys(own)).toEqual(["One", "Two"]);
	}
	const name = "one-time password";
	const broken = await read1Password(
		"001",
		{},
		{ [name]: { totp: "no key!" } },
	);
	expect(broken.data).toEqual({ title: "Shop" });
	expect(broken.own).toEqual({ [name]: ["no key!", "password"] });
});

test("1Password: a password without a login and the earlier ones come along", async () => {
	const { category, data } = await read1Password("005", {
		password: VALUE,
		passwordHistory: [{ value: "Example-0", time: 1_600_000_000 }],
	});
	expect(category).toBe("login");
	expect(data).toEqual({
		title: "Shop",
		password: VALUE,
		passwordHistory: [
			{ password: "Example-0", changedAt: "2020-09-13T12:26:40.000Z" },
		],
	});
});

test("1Password: dates and whole addresses are readable", async () => {
	const card = await read1Password(
		"002",
		{},
		{
			"expiry date": { monthYear: 203208 },
			"valid from": { monthYear: 202801 },
		},
	);
	expect(card.data.expiryDate).toBe("08/2032");
	expect(card.own).toEqual({ "valid from": ["01/2028", "text"] });
	const address = (street: string) => ({
		address: { street, city: "Bern", zip: "3000", state: "BE", country: "ch" },
	});
	const identity = await read1Password(
		"004",
		{},
		{
			"birth date": { date: 500_000_000 },
			"no date": { date: 1e20 },
			address: address("Weg 1"),
			"holiday address": address("Weg 2"),
		},
	);
	expect(identity.data.dateOfBirth).toBe("1985-11-05");
	expect(identity.own).toEqual({ "no date": [String(1e20), "text"] });
	expect(identity.data.addresses).toEqual(
		["Weg 1", "Weg 2"].map((street, index) => ({
			id: `it-address-${index + 1}`,
			...address(street).address,
		})),
	);
	const note = await read1Password("003", {}, { Place: address("Weg 1") });
	expect(note.own).toEqual({ Place: ["Weg 1, 3000, Bern, BE, ch", "text"] });
});

test("1Password: an email account is a login", async () => {
	const { category, data } = await read1Password(
		"111",
		{},
		{ username: { string: "ada" }, password: { concealed: "Example-1" } },
	);
	expect(category).toBe("login");
	expect(data).toMatchObject({ username: "ada", password: "Example-1" });
});

test("files do not come along, and each of them is named, however large it is", async () => {
	const said = async (
		provider: ImportProviderId,
		name: string,
		file: BlobPart,
	) =>
		(await readExport(new File([file], name), provider)).warnings.map(
			(warning) => warningText(warning, m),
		);
	const attachments = ["contract.pdf", "film.mov"].map((filename) => ({
		filename,
	}));
	const own = {
		vaults: [{ id: "v", name: "Home" }],
		items: [
			{ vaultId: "v", category: "login", data: { title: "Shop" }, attachments },
		],
	};
	const [ofBittery = ""] = await said(
		"bittery-bttrx",
		"own.bttrx",
		await zipped("export.json", own),
	);
	const field = {
		title: "Scan",
		id: "f",
		value: { file: { fileName: "film.mov", decryptedSize: 300_000_000 } },
	};
	const item = {
		uuid: "it",
		categoryUuid: "001",
		overview: { title: "Shop" },
		details: {
			sections: [{ fields: [field] }],
			documentAttributes: { fileName: "contract.pdf" },
			loginFields: [{ designation: "username", value: "ada" }],
		},
	};
	const [of1Password = ""] = await said(
		"1password-1pux",
		"other.1pux",
		await zipped("export.data", { vaults: [{ name: "Home", items: [item] }] }),
	);
	for (const words of [ofBittery, of1Password]) {
		expect(words).toContain("Shop");
		expect(words).toContain("contract.pdf");
		expect(words).toContain("film.mov");
	}
});

test("a link shows of a note that came along and was changed since only what stands there now", async () => {
	const table = csv(
		BITWARDEN,
		"Home",
		"",
		"note",
		"Shop",
		"Before",
		"",
		"0",
		"",
		"",
		"",
		"",
	);
	const exports = await Promise.all([
		read("bitwarden", "own.csv", table),
		bitwardenJson({ type: 2, notes: "Before" }),
	]);
	const { data } = await read1Password("003", { notesPlain: "Before" });
	const notes = [...exports.map(({ items: [item] }) => item?.data), data];
	expect(notes).toHaveLength(3);
	for (const data of notes) {
		const form = draftOf("secure-note", "home", data as never);
		const written = itemDataOf({
			...form,
			text: { ...form.text, note: "After" },
		});
		const projection = { data: { category: "secure-note", data } };
		const changed = mergeRuntimeItemDraft(projection as never, written);
		const shared = { ...changed.data, category: "secure-note" };
		const rows = rowsOf(shared as SharedItemPayload, null, m);
		expect(rows.map(({ value }) => value)).toEqual(["After"]);
	}
});
