import type { Item } from "../items/items-provider";
import { byWeight } from "./protects";

export type PasswordProblem = "weak" | "reused";

/** Items that belong together, because they have the same password or because each is easy to guess. */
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
	for (const item of [...logins].sort(byWeight)) {
		const password = item.password ?? "";
		const same = users.get(password);
		if (same) same.push(item);
		else users.set(password, [item]);
	}
	const reused: PasswordGroup[] = [];
	const guessable: Item[] = [];
	let toDo = 0;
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
	const [first, ...others] = guessable;
	return {
		total: logins.length,
		toDo,
		groups: [
			...reused.sort(
				({ items: [a, ...more] }, { items: [b, ...others] }) =>
					byWeight(a, b) || others.length - more.length,
			),
			...(first
				? [
						{
							problem: "weak" as const,
							items: [first, ...others] as [Item, ...Item[]],
							isAlsoWeak: false,
						},
					]
				: []),
		],
	};
}
