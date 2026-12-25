import { expect, test } from "bun:test";
import type { Item } from "../items/items-provider";
import { alike, reportPasswords } from "./password-report";
import cases from "./password-report.cases.json";

const login = (title: string, password: string, tags: string[] = []) =>
	({ id: title, title, password, tags, category: "login" }) as unknown as Item;
/** Core reads the same cases for the native apps. */
for (const { says, items, weak = [], leaked = [], ...expected } of cases)
	test(says, () => {
		const logins = items.map(([title, password, tags], index) => ({
			...login(title as string, password as string, tags as string[]),
			id: `${index}`,
			leak: (leaked as string[]).includes(password as string) ? "leaked" : null,
		}));
		const { total, toDo, groups } = reportPasswords(logins, (password) =>
			(weak as string[]).includes(password),
		);
		expect({
			total,
			toChange: toDo,
			groups: groups.map(({ problem, items }) => [
				problem,
				items.map(({ title }) => title),
			]),
			alsoWeak: groups
				.filter(({ isAlsoWeak }) => isAlsoWeak)
				.map(({ items: [{ title }] }) => title),
		}).toEqual({
			total: expected.total,
			toChange: expected.toChange,
			groups: expected.groups as [string, string[]][],
			alsoWeak: expected.alsoWeak ?? [],
		});
	});

test("only a login with a password counts", () => {
	const note = { ...login("Note", "a"), category: "secure-note" } as Item;
	const items = [login("One", "a"), login("Empty", ""), note];
	const { total, groups } = reportPasswords(items, () => true);
	expect([total, groups.length]).toEqual([1, 1]);
	expect(alike(items[0] as Item, items)).toEqual([]);
});
