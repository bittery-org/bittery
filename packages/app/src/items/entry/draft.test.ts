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
	problemIn,
	removeEntry,
	removeLine,
	withCategory,
	withCodeSetup,
} from "./draft";

const plain = (data: object) => JSON.parse(JSON.stringify(data));

test("an imported card with gaps can get another name, and nothing is made up", () => {
	const card = {
		title: "Imported card",
		cardNumber: "4111 1111 1111 1112",
		billingAddress: "",
	};
	const start = draftOf("credit-card", "vault", card);
	const draft = { ...start, text: { ...start.text, title: "Edited" } };
	expect(problemIn(draft, start)).toBeNull();
	expect(plain(itemDataOf(draft, card))).toEqual({ ...card, title: "Edited" });
});

test("a new card needs a number and a date that can be right", () => {
	const card = newDraft("credit-card", "vault", "Visa");
	const write = (cardNumber: string, expiryDate: string) => ({
		...card,
		text: { ...card.text, cardNumber, expiryDate },
	});
	expect(problemIn(card, null)).toBe("cardNumber");
	expect(problemIn(write("4242 4242 4242 4243", "08 / 29"), null)).toBe(
		"cardNumber",
	);
	expect(problemIn(write("4242 4242 4242 4242", "13 / 29"), null)).toBe(
		"expiryDate",
	);
	const good = write("4242 4242 4242 4242", "08 / 29");
	expect(problemIn(good, null)).toBeNull();
	expect(plain(itemDataOf(good))).toEqual({
		title: "Visa",
		cardNumber: "4242424242424242",
		expiryDate: "08/29",
	});
});

test("a line goes when the form is saved, and can be brought back until then", () => {
	const login = { title: "Shop", notes: "Ring twice", password: "secret" };
	const start = draftOf("login", "vault", login);
	const without = removeLine(start, "notes");
	expect(without.lines).toContain("notes");
	expect(itemDataOf(without, login).notes).toBeUndefined();
	expect(isChanged(without, start, login)).toBe(true);
	expect(isChanged(bringBack(without, "notes"), start, login)).toBe(false);
});

test("an own field that nobody filled in is nothing, and one with only a value is kept", () => {
	const start = newDraft("login", "vault", "Shop");
	const empty = newEntry.text();
	const value = { ...newEntry.secret(), value: "1234" };
	const draft = { ...start, fields: [empty, value] };
	expect(isChanged({ ...start, fields: [empty] }, start)).toBe(false);
	expect(itemDataOf(draft).customFields).toEqual([value]);
	expect(removeEntry(draft, "fields", empty.id).fields).toEqual([value]);
	const marked = removeEntry(draft, "fields", value.id);
	expect(marked.fields).toHaveLength(2);
	expect(itemDataOf(marked).customFields).toBeUndefined();
});

test("a link for one-time codes fills in everything it knows", () => {
	const setup =
		"otpauth://totp/Example:alice?secret=JBSWY3DPEHPK3PXP&issuer=Example&digits=8";
	const draft = withCodeSetup(newDraft("totp", "vault"), setup);
	expect(draft && plain(itemDataOf(draft))).toEqual({
		title: "Example",
		totpSecret: "JBSWY3DPEHPK3PXP",
		totpIssuer: "Example",
		totpAccountName: "alice",
		totpAlgorithm: "SHA1",
		totpDigits: 8,
		totpPeriod: 30,
	});
	expect(withCodeSetup(newDraft("totp", "vault"), "hello")).toBeNull();
});

test("taking the codes away from a login leaves nothing of them behind", () => {
	const login = {
		title: "Shop",
		totpSecret: "JBSWY3DPEHPK3PXP",
		totpIssuer: "Shop",
		totpDigits: 6 as const,
	};
	const start = draftOf("login", "vault", login);
	const data = itemDataOf(removeLine(start, "totpSecret"), login);
	expect({ ...login, ...data }).toMatchObject({
		totpSecret: undefined,
		totpIssuer: undefined,
		totpDigits: undefined,
	});
	expect(problemIn(removeLine(start, "totpSecret"), start)).toBeNull();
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

test("the address of a website is stored whole and shown short", () => {
	const login = { title: "Shop", url: "https://shop.example/" };
	const start = draftOf("login", "vault", login);
	expect(start.text.url).toBe("shop.example");
	expect(itemDataOf(start, login).url).toBe("https://shop.example/");
	const moved = { ...start, text: { ...start.text, url: "new.example" } };
	expect(itemDataOf(moved, login).url).toBe("https://new.example");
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
