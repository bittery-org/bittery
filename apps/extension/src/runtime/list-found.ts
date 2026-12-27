/** What fits a field of a website, out of every open Account. */

import type {
	BiometricHardware,
	PageValue,
	RuntimeClient,
} from "@bittery/client-runtime/client";
import type {
	ItemEditGuard,
	ItemsProjection,
} from "@bittery/client-runtime/protocol";
import { hasEncryption, hostOf } from "../lib/address";
import { type CodeTarget, targetsFor, withCodes } from "./code-desk";
import { type FillKind, KIND_OF } from "./fill-messages";
import type { ListContent, ListRow } from "./list-messages";
import { faceOf, ready } from "./store";
import { whoseOf } from "./whose";

type Client = Pick<
	RuntimeClient,
	"session" | "items" | "findLogins" | "readTotpLink" | "setLoginCode"
>;
type Accounts = Parameters<typeof whoseOf>[0];

const MOST_ROWS = 20;
/** As long as anywhere in Bittery, and what Core can make. */
const USUAL_LENGTH = 16;
export const SHORTEST = 8;
export const LONGEST = 40;

export type ListKind = FillKind | "newPassword";

/** What the page says about the field. */
export interface Wanted {
	/** The most characters of a new password. */
	longest: number;
	values: PageValue[];
	/** It takes a one-time code. */
	isCode: boolean;
}

export interface Choice {
	guard?: ItemEditGuard | null;
	accountId: string;
	itemId: string;
}

export interface Found {
	content: ListContent;
	/** One for each of `all`. */
	choices: Choice[];
	/** Every row, with what somebody can write to find it. */
	all?: { row: ListRow; words: string }[];
	/** Logins that may get one-time codes. */
	targets?: CodeTarget[];
}

/**
 * `null` when there is nothing to say at this field. With `"hint"` there is something that only the person
 * may hear: a page chooses its own name, and would learn from it where somebody has a login.
 */
export async function find(
	client: Client,
	kind: ListKind,
	origin: string,
	biometrics: BiometricHardware | null,
	wanted: Wanted,
): Promise<Found | "hint" | null> {
	// Whoever makes one there would send it for everybody to read.
	if (kind === "newPassword" && !hasEncryption(origin)) return null;
	const accounts = await ready(client.session(), (it) =>
		it.state === "loading" ? undefined : it.accounts,
	);
	const open = accounts.filter(({ access }) => access === "unlocked");
	if (open.length === 0)
		return accounts.length === 0 ||
			accounts.some(({ access }) => access === "locked")
			? { content: { type: "locked", biometrics }, choices: [] }
			: null;
	if (kind === "newPassword") return newPassword(wanted);
	const shown = new Map(
		await Promise.all(
			open.map(async ({ accountId }) => {
				const items = await ready(client.items(accountId), (it) =>
					it.state === "ready"
						? it.value
						: it.state === "failed"
							? null
							: undefined,
				);
				return [accountId, items] as const;
			}),
		),
	);
	return kind === "login"
		? findLogins(client, origin, wanted.isCode, accounts, shown)
		: findEntries(kind, origin, wanted.values, accounts, shown);
}

function newPassword({ longest }: Wanted): Found | null {
	if (longest < SHORTEST) return null;
	const length = Math.min(USUAL_LENGTH, longest);
	return { content: { type: "newPassword", length, longest }, choices: [] };
}

type Shown = ReadonlyMap<string, ItemsProjection | null>;

async function findLogins(
	client: Client,
	origin: string,
	isCode: boolean,
	accounts: Accounts,
	shown: Shown,
): Promise<Found | "hint" | null> {
	const { logins: all, similar, sameHost } = await client.findLogins(origin);
	// Where a page wants nothing but a code, the others have nothing for it.
	const logins = isCode ? await withCodes(client, all) : all;
	const targets =
		isCode && hasEncryption(origin) ? await targetsFor(client, all) : [];
	if (targets.length > 0)
		return {
			content: {
				type: "code",
				host: new URL(origin).host,
				logins: targets.map(
					({ accountId: _, itemId: __, guard: _guard, ...login }) => login,
				),
				step: { type: "offer" },
			},
			choices: [],
			targets,
		};
	if (logins.length === 0) return similar || sameHost?.length ? "hint" : null;
	const hasTwins = new Set(logins.map(({ title }) => title)).size > 1;
	const entries = logins.map((it) => ({
		...it,
		title: it.userName || it.title,
		note: [
			!it.isExact && hostOf(it.address),
			hasTwins && it.userName && it.title,
		]
			.filter(Boolean)
			.join(" · "),
	}));
	return listOf("login", [], entries, accounts, shown);
}

/** Cards or persons. They belong to no website, and the one that was used last comes first. */
function findEntries(
	kind: "card" | "person",
	origin: string,
	values: readonly PageValue[],
	accounts: Accounts,
	shown: Shown,
): Found | null {
	// Core refuses them there, whoever chooses.
	if (!hasEncryption(origin)) return null;
	const gives = values.filter((it) => KIND_OF[it] === kind);
	if (gives.length === 0) return null;
	const category = kind === "card" ? "credit-card" : "identity";
	const entries = [...shown].flatMap(([accountId, items]) =>
		(items?.items ?? [])
			.filter((it) => !it.deletedAt && !it.unsaved)
			.flatMap(({ itemId, vaultId, data, editGuard }) => {
				if (data.category !== category) return [];
				const { title } = data.data;
				const note =
					data.category === "credit-card"
						? `•••• ${data.data.cardNumber?.slice(-4) ?? ""}`
						: data.category === "identity"
							? (data.data.addresses?.[0]?.street ?? "")
							: "";
				const usedAt = items?.lastUsed.items[itemId] ?? "";
				return [
					{ accountId, itemId, vaultId, title, note, usedAt, guard: editGuard },
				];
			}),
	);
	if (entries.length === 0) return null;
	entries.sort((a, b) => b.usedAt.localeCompare(a.usedAt));
	return listOf(kind, gives, entries, accounts, shown);
}

interface Entry extends Choice {
	vaultId: string;
	title: string;
	note: string;
	losesEncryption?: boolean;
	/** Only of a login: it was saved for this page, and not for another one of the same website. */
	isExact?: boolean;
}

function listOf(
	kind: FillKind,
	gives: PageValue[],
	entries: readonly Entry[],
	accounts: Accounts,
	shown: Shown,
): Found {
	const vaultOf = ({ accountId, vaultId }: Entry) =>
		shown.get(accountId)?.vaults.find((vault) => vault.vaultId === vaultId);
	const whose = whoseOf(accounts, entries, (it) =>
		JSON.stringify([it.title, it.note, vaultOf(it)?.name ?? ""]),
	);
	const all = entries.map((it, at) => {
		const vault = vaultOf(it);
		const row: ListRow = {
			at,
			title: it.title,
			note: [it.note, vault?.name, whose[at]].filter(Boolean).join(" · "),
			vault: faceOf(vault),
			losesEncryption: it.losesEncryption ?? false,
		};
		return { row, words: plain(`${row.title} ${row.note}`) };
	});
	return {
		all,
		choices: entries.map(({ accountId, itemId, guard }) => ({
			accountId,
			itemId,
			...(guard && { guard }),
		})),
		content: {
			type: "rows",
			kind,
			gives,
			// Of anything else somebody has to read first what it is.
			marked: entries[0]?.isExact ? 0 : null,
			rows: rowsFor(all, ""),
			query: "",
		},
	};
}

/** Without marks and capitals, so that "muller" finds "Müller". */
const plain = (text: string) =>
	text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

function rowsFor(all: NonNullable<Found["all"]>, text: string): ListRow[] {
	const wanted = plain(text).split(/\s+/).filter(Boolean);
	return all
		.filter(({ words }) => wanted.every((word) => words.includes(word)))
		.slice(0, MOST_ROWS)
		.map(({ row }) => row);
}

/**
 * Only what fits stays there, and without a hit nothing does. The page sees whether the list is there, so
 * it is only for logins, which belong to this page.
 */
export function filtered(
	{ all, content }: { all?: Found["all"]; content: { type: string } },
	text: string,
): ListContent | null {
	const list = content as ListContent;
	if (list.type !== "rows" || list.kind !== "login" || !all) return null;
	const rows = rowsFor(all, text);
	return rows.length > 0 ? { ...list, rows, marked: null, query: text } : null;
}
