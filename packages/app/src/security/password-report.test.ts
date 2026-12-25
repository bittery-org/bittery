import { expect, test } from "bun:test";
import type { Item } from "../items/items-provider";
import {
	alike,
	type PasswordProblem,
	reportPasswords,
} from "./password-report";
import cases from "./password-report.cases.json";

const login = (title: string, password: string, tags: string[] = []) =>
	({ id: title, title, password, tags, category: "login" }) as unknown as Item;
interface Case {
	says: string;
	items: [title: string, password: string, tags?: string[]][];
	weak?: string[];
	leaked?: string[];
	total: number;
	toChange: number;
	groups: [PasswordProblem, string[]][];
	/** The first Item of each such group. */
	alsoWeak?: string[];
}

/** Core reads the same cases for the native apps. */
for (const each of cases as Case[])
	test(each.says, () => {
		const { weak = [], leaked = [], alsoWeak = [] } = each;
		const logins = each.items.map(
			([title, password, tags], index): Item => ({
				...login(title, password, tags),
				id: `${index}`,
				leak: leaked.includes(password) ? "leaked" : null,
			}),
		);
		const report = reportPasswords(logins, (password) =>
			weak.includes(password),
		);
		expect([report.total, report.toDo]).toEqual([each.total, each.toChange]);
		const titles = (items: readonly Item[]) => items.map(({ title }) => title);
		expect(
			report.groups.map(({ problem, items }) => [problem, titles(items)]),
		).toEqual(each.groups);
		const weakToo = report.groups.filter(({ isAlsoWeak }) => isAlsoWeak);
		expect(weakToo.map(({ items: [{ title }] }) => title)).toEqual(alsoWeak);
	});

test("only a login with a password counts", () => {
	const note = { ...login("Note", "a"), category: "secure-note" } as Item;
	const items = [login("One", "a"), login("Empty", ""), note];
	const { total, groups } = reportPasswords(items, () => true);
	expect([total, groups.length]).toEqual([1, 1]);
	expect(alike(items[0] as Item, items)).toEqual([]);
});
