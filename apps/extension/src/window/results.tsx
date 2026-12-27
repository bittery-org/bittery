/** What the window lists: at the start for the page below it, and what somebody looks for. */

import {
	type Item,
	labelOf,
	latestFirst,
	readShortForm,
	useItems,
} from "@bittery/app/for-extension";
import type { RuntimeVaultOption } from "@bittery/client-runtime/presentation";
import {
	useRuntimeClient,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, cn, fits } from "@bittery/ui";
import { IconChevronDown, IconPlus } from "@bittery/ui/icons";
import { type ReactNode, useEffect, useMemo, useState } from "react";
import { hostOf } from "@/lib/address";
import { Surface } from "@/look/surface";
import type { WindowSearch } from "../runtime/panel";
import { useWindowTransport, windowRequest } from "./app";
import { hasFieldsFor, type PageBelow } from "./page";
import { SimilarPage } from "./warnings";

const MOST_RECENT = 6;
const MOST_FOUND = 40;
const MOST_VAULTS = 3;
/** With more than this the ones used last are enough to begin with. */
const MANY_HERE = 6;
const FIRST_HERE = 3;

/** What a list consists of: headings, Items and Vaults to look into. */
export type Part =
	| { kind: "heading"; key: string; children: ReactNode }
	| { kind: "place"; key: string; children: ReactNode }
	| { kind: "items"; key: string; items: Item[]; isHere?: boolean }
	| {
			kind: "vaults";
			key: string;
			vaults: (RuntimeVaultOption & { itemCount: number })[];
	  };

/** Before anybody types: what belongs to the page below, and what was used last. */
export function useStart(
	page: PageBelow | null,
	showsAll: boolean,
	showAll: () => void,
	createLogin: () => void,
) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const { accounts, accountId } = useRuntimeSession();
	const { listedItems, items } = useItems();
	const byId = useMemo(
		() => new Map(listedItems.map((item) => [item.id, item])),
		[listedItems],
	);
	/** Core looks into every open Account, and the window shows one. */
	const isHere = (login: { accountId: string }) =>
		login.accountId === accountId;
	const logins = (page?.found.logins ?? []).filter(isHere);
	const here = logins.flatMap(({ itemId }) => byId.get(itemId) ?? []);
	const shown =
		here.length > MANY_HERE && !showsAll ? here.slice(0, FIRST_HERE) : here;
	const usedLast = useMemo(
		() =>
			[...listedItems].sort((a, b) => latestFirst(a.lastUsedAt, b.lastUsedAt)),
		[listedItems],
	);
	/** They belong to no page. Where one has fields for them, they are what somebody needs. */
	const fitting = (category: Item["category"]) =>
		usedLast
			.filter((it) => it.category === category && hasFieldsFor(page, it))
			.slice(0, FIRST_HERE);
	const people = fitting("identity");
	const cards = fitting("credit-card");
	const isAnyHere = here.length + people.length + cards.length > 0;
	/** Other services of the same computer at home. None of them is meant here. */
	const sameHost = (page?.found.sameHost ?? []).filter(isHere);
	const beside = sameHost.flatMap(({ itemId }) => byId.get(itemId) ?? []);
	const above = new Set([...here, ...beside, ...people, ...cards]);
	const recent = usedLast
		.filter((item) => item.lastUsedAt !== null && !above.has(item))
		.slice(0, MOST_RECENT);
	const similar = page?.found.similar;
	const elsewhere = accounts.filter(
		(it) =>
			!isHere(it) &&
			page?.found.logins.some((login) => login.accountId === it.accountId),
	);
	const place = (key: string, children: ReactNode): Part => ({
		kind: "place",
		key,
		children,
	});
	const parts: Part[] = [];
	if (people.length > 0)
		parts.push(
			{ kind: "heading", key: "for-people", children: m.window_people() },
			{ kind: "items", key: "people", items: people },
		);
	if (cards.length > 0)
		parts.push(
			{ kind: "heading", key: "for-cards", children: m.window_cards() },
			{ kind: "items", key: "cards", items: cards },
		);
	if (items.length === 0)
		parts.push(
			place(
				"empty",
				<Nothing
					title={m.window_empty_title()}
					action={
						<Button variant="main" size="wide" onClick={createLogin}>
							<IconPlus />
							{m.window_new_login()}
						</Button>
					}
				>
					{m.window_empty_text()}
				</Nothing>,
			),
		);
	else if (page && similar)
		parts.push(
			place(
				"similar",
				<SimilarPage
					login={similar.login}
					isSuspicious={similar.isSuspicious}
					host={page.host}
				/>,
			),
		);
	else if (page && here.length === 0 && beside.length > 0)
		parts.push(
			{
				kind: "heading",
				key: "for-beside",
				children: m.window_same_host(),
			},
			{ kind: "items", key: "beside", items: beside, isHere: true },
		);
	else if (page && here.length > 0) {
		parts.push({
			kind: "heading",
			key: "for-page",
			children: m.window_for_page({ host: page.host }),
		});
		parts.push({ kind: "items", key: "here", items: shown, isHere: true });
		if (shown.length < here.length)
			parts.push(
				place(
					"all",
					<Button variant="quiet" onClick={showAll} className="mx-3.25 mt-1">
						<IconChevronDown />
						{m.window_all_for_page({ count: here.length })}
					</Button>,
				),
			);
	} else if (page && !isAnyHere)
		parts.push(
			place(
				"nothing",
				<Nothing
					title={m.window_nothing_title()}
					action={
						<Button size="wide" onClick={createLogin}>
							<IconPlus />
							{m.window_new_login()}
						</Button>
					}
				>
					{m.window_nothing_text({ host: page.host })}
				</Nothing>,
			),
		);
	if (elsewhere.length > 0)
		parts.push(
			place(
				"elsewhere",
				<div className="mx-3 mt-1 flex flex-wrap justify-center">
					{elsewhere.map((account) => (
						<Button
							key={account.accountId}
							variant="quiet"
							onClick={() => runtime.selectAccount(account.accountId)}
						>
							{m.window_elsewhere({ account: labelOf(account, accounts) })}
						</Button>
					))}
				</div>,
			),
		);
	if (recent.length > 0)
		parts.push(
			{ kind: "heading", key: "last-used", children: m.used_last() },
			{ kind: "items", key: "recent", items: recent },
		);
	return {
		parts,
		onlyId: here.length === 1 ? here[0]?.id : null,
		/** Whether this row is a login for the page itself. */
		isLogin: (id: string | undefined) =>
			logins.some(({ itemId }) => itemId === id),
		/** What it was saved for, where that is another service of the same computer. */
		besideOf: (item: Item) => sameHost.find((it) => it.itemId === item.id),
		loginOf: (item: Item) => logins.find(({ itemId }) => itemId === item.id),
		/**
		 * Whoever is on a website looks for a user name. The address stands there only where it is not the one
		 * of the page itself, and the title only where they differ.
		 */
		wordsOf: (item: Item): { title: string; note: string } | undefined => {
			const all = [...logins, ...sameHost];
			const login = all.find(({ itemId }) => itemId === item.id);
			if (login === undefined) return undefined;
			const hasTitles = new Set(all.map(({ title }) => title)).size > 1;
			return {
				title: login.userName || login.title,
				note: [
					!login.isExact && hostOf(login.address),
					(hasTitles || beside.includes(item)) && login.userName && login.title,
					login.vaultName,
				]
					.filter(Boolean)
					.join(" · "),
			};
		},
	};
}

/** Vaults first: whoever types a customer wants the customer. Inside a Vault only what is in it. */
export function useFound(query: string, vaultId: string | undefined): Part[] {
	const { m } = useI18n();
	const { accountId, listedItems, sortedVaults } = useItems();
	const transport = useWindowTransport();
	const [found, setFound] = useState<WindowSearch>();
	useEffect(() => {
		if (!accountId || (!query.trim() && !vaultId)) {
			setFound(undefined);
			return;
		}
		const cancel = new AbortController();
		windowRequest(
			transport,
			{ type: "searchWindow", accountId, query, vaultId },
			cancel.signal,
		).then(
			(result: WindowSearch) => {
				if (!cancel.signal.aborted) setFound(result);
			},
			() => {
				if (!cancel.signal.aborted) setFound(undefined);
			},
		);
		return () => cancel.abort();
	}, [accountId, query, vaultId, transport]);
	const isShort = query.trim().length < 2;
	const { vaultIds: named } = readShortForm(query, sortedVaults);
	const vaults =
		vaultId !== undefined || isShort || !found
			? []
			: sortedVaults
					.filter(({ id, name }) => named.has(id) || fits(name, query))
					.slice(0, MOST_VAULTS)
					.map((vault) => ({
						...vault,
						itemCount: found.counts[vault.id] ?? 0,
					}));
	const items = (found?.hits ?? [])
		.slice(0, MOST_FOUND)
		.flatMap((id) => listedItems.find((it) => it.id === id) ?? []);
	const parts: Part[] = [];
	if (vaults.length > 0) parts.push({ kind: "vaults", key: "vaults", vaults });
	if (items.length > 0) parts.push({ kind: "items", key: "found", items });
	if (parts.length === 0)
		parts.push({
			kind: "place",
			key: "nothing",
			children: (
				<Nothing title={m.search_nothing({ query })}>
					{m.search_nothing_text()}
				</Nothing>
			),
		});
	return parts;
}

/** With something to do about it on a surface, else in the middle of the empty window. */
const Nothing = ({
	title,
	action,
	children,
}: {
	title: string;
	action?: ReactNode;
	children: ReactNode;
}) => {
	const words = (
		<>
			<h2 className="text-balance font-semibold text-lead tracking-lead">
				{title}
			</h2>
			<p
				className={cn(
					"text-ink-soft [overflow-wrap:anywhere]",
					action ? "mt-0.5 mb-3.5 text-pretty" : "mt-1 text-balance",
				)}
			>
				{children}
			</p>
		</>
	);
	return action ? (
		<Surface className="text-center">
			{words}
			{action}
		</Surface>
	) : (
		<section className="px-10 pt-10 text-center">{words}</section>
	);
};
