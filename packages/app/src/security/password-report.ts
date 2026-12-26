/*
 * The native apps get the same from `runtime/password_report.rs` in Core: whoever changes one of them
 * changes the other one too.
 */
import type { Item } from "../items/items-provider";
import { byWeight } from "./protects";

export type PasswordProblem = "leaked" | "weak" | "reused";

/** Items that belong together: each is in a data leak or easy to guess, or they have the same password. */
export interface PasswordGroup {
	problem: PasswordProblem;
	items: readonly [Item, ...Item[]];
	/** Several Items with one password that is easy to guess as well. */
	isAlsoWeak: boolean;
}

export interface PasswordReport {
	/** All passwords. */
	total: number;
	/** How many really have to be changed: the last one with the same password may keep it. */
	toDo: number;
	/** What matters most first. */
	groups: readonly PasswordGroup[];
}

const hasPassword = ({ category, password }: Item) =>
	category === "login" && Boolean(password);

export const passwordsOf = (items: readonly Item[]): ReadonlySet<string> =>
	new Set(items.filter(hasPassword).map(({ password }) => password ?? ""));

/** The other Items with the password of this one. */
export const alike = (item: Item, items: readonly Item[]): Item[] =>
	items.filter(
		(other) =>
			other.id !== item.id &&
			hasPassword(other) &&
			other.password === item.password,
	);

export function reportPasswords(
	items: readonly Item[],
	isWeak: (password: string) => boolean,
): PasswordReport {
	const users = new Map<string, Item[]>();
	const logins = items.filter(hasPassword);
	const sorted = [...logins].sort(byWeight);
	const leaked = sorted.filter(({ leak }) => leak === "leaked");
	for (const item of sorted.filter(({ leak }) => leak !== "leaked")) {
		const password = item.password ?? "";
		const same = users.get(password);
		if (same) same.push(item);
		else users.set(password, [item]);
	}
	const reused: PasswordGroup[] = [];
	const guessable: Item[] = [];
	let toDo = leaked.length;
	for (const [password, [first, ...others]] of users) {
		if (!first) continue;
		const isGuessable = isWeak(password);
		toDo += others.length + (isGuessable ? 1 : 0);
		if (others.length > 0)
			reused.push({
				problem: "reused",
				items: [first, ...others],
				isAlsoWeak: isGuessable,
			});
		else if (isGuessable) guessable.push(first);
	}
	return {
		total: logins.length,
		toDo,
		groups: [
			...alone("leaked", leaked),
			...reused.sort(
				({ items: [a, ...more] }, { items: [b, ...others] }) =>
					byWeight(a, b) || others.length - more.length,
			),
			...alone("weak", guessable),
		],
	};
}

/** One group for all Items that have this problem, whatever the others have. */
function alone(
	problem: PasswordProblem,
	[first, ...others]: readonly Item[],
): PasswordGroup[] {
	return first
		? [{ problem, items: [first, ...others], isAlsoWeak: false }]
		: [];
}
