import { expect, test } from "bun:test";
import {
	bringBack,
	draftOf,
	fileChangesOf,
	isChanged,
	isContentChanged,
	itemDataOf,
	newDraft,
	newEntry,
	removedPasskeysOf,
	removeEntry,
	removeLine,
	withCategory,
	withCodeSetup,
} from "./draft";

const plain = (data: object) => JSON.parse(JSON.stringify(data));

test("an opened form is no change, and it sends what somebody reads", () => {
	const card = {
		title: "Imported card",
		cardNumber: "4111111111111112",
		expiryDate: "08/29",
		billingAddress: "",
	};
	const start = draftOf("credit-card", "vault", card);
	expect(isChanged(start, start, card)).toBe(false);
	// Core has the tests for what it makes of these.
	expect(itemDataOf(start, card)).toMatchObject({
		cardNumber: "4111 1111 1111 1112",
		expiryDate: "08 / 29",
	});
});

test("a day of birth is written in the language of the app, and an imported one stays", () => {
	const birthdayOf = (before: string, written?: string) => {
		const person = { title: "Lena", dateOfBirth: before };
		const start = draftOf("identity", "vault", person);
		const dateOfBirth = written ?? start.text.dateOfBirth;
		const draft = { ...start, text: { ...start.text, dateOfBirth } };
		return itemDataOf(draft, person).dateOfBirth;
	};
	expect(birthdayOf("1984-05-14")).toBe("1984-05-14");
	expect(birthdayOf("1984-05-14", "05/15/1984")).toBe("1984-05-15");
	expect(birthdayOf("05/14/1984")).toBe("05/14/1984");
	// Core refuses what is no day.
	expect(birthdayOf("", "02/30/1984")).toBe("02/30/1984");
});

test("a line goes when the form is saved, and can be brought back until then", () => {
	const login = { title: "Shop", notes: "Ring twice", password: "secret" };
	const start = draftOf("login", "vault", login);
	const without = removeLine(start, "notes");
	expect(without.lines).toContain("notes");
	const change = itemDataOf(without, login);
	expect({ ...login, ...change }.notes).toBeUndefined();
	expect(isChanged(without, start, login)).toBe(true);
	expect(isChanged(bringBack(without, "notes"), start, login)).toBe(false);
});

test("an own field that nobody filled in is nothing, and one with only a value is kept", () => {
	const start = newDraft("login", "vault", "Shop");
	const empty = newEntry.text();
	const value = { ...newEntry.secret(), value: "1234" };
	const draft = { ...start, fields: [empty, value] };
	expect(isChanged({ ...start, fields: [empty] }, start)).toBe(false);
	expect(removeEntry(draft, "fields", empty.id).fields).toEqual([value]);
	const marked = removeEntry(draft, "fields", value.id);
	expect(marked.fields).toHaveLength(2);
	expect(itemDataOf(marked).customFields).toEqual([empty]);
});

test("a link for one-time codes fills in everything it knows", () => {
	const draft = withCodeSetup(newDraft("totp", "vault"), {
		secret: "JBSWY3DPEHPK3PXP",
		issuer: "Example",
		accountName: "alice",
		algorithm: "SHA1",
		digits: 8,
		period: 30,
	});
	expect(draft.lines).toEqual(["codeSettings"]);
	expect(plain(itemDataOf(draft))).toMatchObject({
		title: "Example",
		totpSecret: "JBSW Y3DP EHPK 3PXP",
		totpIssuer: "Example",
		totpAccountName: "alice",
		totpDigits: 8,
	});
});

test("the key of the codes is named only if somebody could see it", () => {
	const login = {
		title: "Shop",
		totpSecret: "JBSWY3DPEHPK3PXP",
		totpIssuer: "Shop",
		totpDigits: 6 as const,
	};
	const start = draftOf("login", "vault", login);
	const without = itemDataOf(removeLine(start, "totpSecret"), login);
	expect(without.totpSecret).toBe("");
	const { totpSecret: _, ...unknown } = login;
	const hidden = itemDataOf(draftOf("login", "vault", unknown), unknown);
	expect(hidden.totpSecret).toBeUndefined();
	expect(plain(hidden)).toMatchObject({ totpIssuer: "Shop", totpDigits: 6 });
});

test("another kind keeps the name, the note and the tags", () => {
	const login = newDraft("login", "vault", "Door");
	const draft = withCategory(
		{ ...login, tags: ["House"], lines: ["tags"] },
		"secure-note",
	);
	expect(draft.text.title).toBe("Door");
	expect(draft.tags).toEqual(["House"]);
	expect(draft.lines).toEqual(["tags"]);
});

test("the address of a website is shown short", () => {
	const login = { title: "Shop", url: "https://shop.example/" };
	const start = draftOf("login", "vault", login);
	expect(start.text.url).toBe("shop.example");
});

test("files are added, renamed and removed when the form is saved", () => {
	const start = draftOf("login", "vault", { title: "Shop" }, [
		{ id: "a", name: "a.txt", fileSize: 1 },
		{ id: "b", name: "b.txt", fileSize: 1 },
	]);
	const added = newEntry.file(new File(["x"], "c.txt"));
	const draft = removeEntry(
		{
			...start,
			files: [
				...start.files.map((file) =>
					file.id === "a" ? { ...file, name: "z.txt" } : file,
				),
				added,
			],
		},
		"files",
		"b",
	);
	const changes = fileChangesOf(draft, start);
	expect(changes.renamed).toEqual([{ id: "a", name: "z.txt" }]);
	expect(changes.removed).toEqual(["b"]);
	expect(changes.added.map(({ name }) => name)).toEqual(["c.txt"]);
	expect(isChanged(draft, start, { title: "Shop" })).toBe(true);
	expect(
		removeEntry(draft, "files", added.id).files.map(({ id }) => id),
	).toEqual(["a", "b"]);
});

test("a file is no content of the Item, whatever somebody does with it", () => {
	const start = draftOf("login", "vault", { title: "Shop" }, [
		{ id: "a", name: "a.txt", fileSize: 1 },
	]);
	const without = removeEntry(start, "files", "a");
	expect(isChanged(without, start, { title: "Shop" })).toBe(true);
	expect(isContentChanged(without, start, { title: "Shop" })).toBe(false);
	const typed = { ...without, text: { ...start.text, username: "lena" } };
	expect(isContentChanged(typed, start, { title: "Shop" })).toBe(true);
});

test("a passkey goes when the form is saved, and is no text that anybody sends", () => {
	const passkey = (credentialId: string) =>
		({
			credentialId,
			rpId: "shop.example",
			rpName: "",
			userName: "lena",
		}) as never;
	const login = { title: "Shop", passkeys: [passkey("old"), passkey("new")] };
	const start = draftOf("login", "vault", login);
	const without = removeEntry(start, "passkeys", "old");
	expect(without.passkeys).toHaveLength(2);
	expect(removedPasskeysOf(without)).toEqual(["old"]);
	expect(isContentChanged(without, start, login)).toBe(true);
	expect(isChanged(bringBack(without, "old"), start, login)).toBe(false);
	expect(itemDataOf(without, login)).not.toHaveProperty("passkeys");
});
