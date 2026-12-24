import { m } from "@bittery/i18n/paraglide/messages";
import type { Item } from "../items/items-provider";
import { type Protected, protectedBy } from "./protects";

const YEAR_MS = 365 * 86_400_000;

const words = {
	money: m.protects_money,
	home: m.protects_home,
	server: m.protects_server,
	domain: m.protects_domain,
	accounts: m.protects_accounts,
	code: m.protects_code,
	person: m.protects_person,
	files: m.protects_files,
} satisfies Record<Protected, () => string>;

const behind = {
	money: m.behind_money,
	home: m.behind_home,
	server: m.behind_server,
	domain: m.behind_domain,
	accounts: m.behind_accounts,
	code: m.behind_code,
	person: m.behind_person,
	files: m.behind_files,
} satisfies Record<Protected, () => string>;

/** What somebody gets into who has read this password in a leak. */
export function leakWord(item: Item): string | undefined {
	const what = protectedBy(item);
	return what && behind[what]();
}

/** Why this password matters. If Bittery does not know, it says how long the password is, and how old. */
export function protectionWord(item: Item, now = Date.now()): string {
	const what = protectedBy(item);
	if (what) return words[what]();
	return [
		m.password_length({ count: [...(item.password ?? "")].length }),
		ageWord(item, now),
	].join(", ");
}

/** A password is as old as its Item, or as the change that brought it. */
function ageWord({ passwordHistory, createdAt }: Item, now: number): string {
	const since = Math.max(
		Date.parse(createdAt),
		...(passwordHistory ?? []).map(({ changedAt }) => Date.parse(changedAt)),
	);
	const years = Math.round((now - since) / YEAR_MS);
	if (years < 1) return m.password_since_this_year();
	return years === 1
		? m.password_since_one_year()
		: m.password_since_years({ count: years });
}
