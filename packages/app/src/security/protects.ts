import { plain } from "@bittery/ui";
import type { Item } from "../items/items-provider";

/**
 * What somebody gets into with a password, besides the website itself. The worst comes first.
 * Core has the same words in `runtime/protects.rs`: whoever changes one of them changes the other one too.
 */
const PROTECTS = [
	[
		"money",
		/paypal|(?<!daten)bank|\bn26|stripe|sumup|shopify|zahlung|payment|buchhaltung/,
	],
	["home", /fritz|router/],
	["server", /hetzner|ssh|ftp|docker|hosting|datenbank|database|nas\b/],
	["domain", /ionos|cloudflare|domain|dns/],
	["accounts", /google|apple|mail(?!chimp)/],
	["code", /github|gitlab|\bgit\b/],
	["person", /krankenkasse|elster|finanzamt|versicherung|insurance|rente/],
	["files", /dropbox|icloud|onedrive|nextcloud|wetransfer/],
] as const;

export type Protected = (typeof PROTECTS)[number][0];
export const PROTECTION_ORDER: readonly Protected[] = PROTECTS.map(
	([name]) => name,
);

const rankOf = ({ title, tags }: Pick<Item, "title" | "tags">) => {
	const words = plain([title, ...tags].join(" "));
	const rank = PROTECTS.findIndex(([, names]) => names.test(words));
	return rank < 0 ? PROTECTS.length : rank;
};

export const protectedBy = (item: Item): Protected | undefined =>
	PROTECTS[rankOf(item)]?.[0];

/** The one that matters most first, and otherwise by name. */
export const byWeight = (a: Item, b: Item) =>
	rankOf(a) - rankOf(b) || a.title.localeCompare(b.title);
