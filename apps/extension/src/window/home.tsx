import {
	type Item,
	ItemSearch,
	kindName,
	latestFirst,
	readShortForm,
	useItems,
	VaultSign,
} from "@bittery/app/for-extension";
import type { LoginForPage } from "@bittery/client-runtime/client";
import type { RuntimeVaultOption } from "@bittery/client-runtime/presentation";
import { errorText } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import {
	Avatar,
	Button,
	FoundText,
	fits,
	IconButton,
	SearchField,
	Spinner,
	toast,
} from "@bittery/ui";
import {
	IconChevronDown,
	IconChevronLeft,
	IconChevronRight,
	IconLock,
	IconTriangleAlert,
} from "@bittery/ui/icons";
import { type KeyboardEvent, type ReactNode, useMemo, useState } from "react";
import { useI18n } from "@/providers/i18n-provider";
import { differenceOf } from "./difference";
import { Entry } from "./entry";
import { Heading, Sheet } from "./frame";
import { openWebsite, type PageBelow, usePageBelow } from "./page";

const MOST_RECENT = 6;
const MOST_FOUND = 40;
const MOST_VAULTS = 3;
/** With more than this the ones used last are enough to begin with. */
const MANY_HERE = 6;
const FIRST_HERE = 3;

/** What a list consists of: headings, Items and Vaults to look into. */
type Part =
	| { kind: "heading"; key: string; children: ReactNode }
	| { kind: "place"; key: string; children: ReactNode }
	| { kind: "items"; key: string; items: Item[]; isHere?: boolean }
	| { kind: "vaults"; key: string; vaults: RuntimeVaultOption[] };

export function Home({ name }: { name: string }) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const { listedItems, state, accountId, vaultById } = useItems();
	const page = usePageBelow(listedItems);
	const [query, setQuery] = useState("");
	const [vaultId, setVaultId] = useState<string>();
	const [openId, setOpenId] = useState<string | null>();
	const [chosen, setChosen] = useState(-1);
	const [showsAll, setShowsAll] = useState(false);
	const isSearching = query.trim() !== "" || vaultId !== undefined;
	const found = useFound(query, vaultId);
	const start = useStart(page, showsAll, () => setShowsAll(true));
	const parts = isSearching ? found : start.parts;
	const rows = parts.flatMap((part) =>
		part.kind === "items"
			? part.items.map(({ id }) => id)
			: part.kind === "vaults"
				? part.vaults.map(({ id }) => `vault:${id}`)
				: [],
	);
	// A single Login for this page is the answer, so it lies open until somebody closes it.
	const shownId = openId === undefined && !isSearching ? start.onlyId : openId;

	const search = (next: string) => {
		setQuery(next);
		setOpenId(undefined);
		setChosen(next.trim() === "" ? -1 : 0);
	};
	const enter = (id: string | undefined) => {
		setQuery("");
		setVaultId(id);
		setOpenId(undefined);
		setChosen(-1);
	};
	const press = (row: string | undefined) => {
		if (row?.startsWith("vault:")) return enter(row.slice("vault:".length));
		if (row) setOpenId(row === shownId ? null : row);
	};
	const onKeyDown = (event: KeyboardEvent) => {
		if (event.key === "ArrowDown" || event.key === "ArrowUp") {
			event.preventDefault();
			const next = chosen + (event.key === "ArrowDown" ? 1 : -1);
			setChosen(Math.max(0, Math.min(rows.length - 1, next)));
		} else if (event.key === "Enter") {
			event.preventDefault();
			press(rows[Math.max(0, chosen)]);
		} else if (event.key === "Escape" && isSearching) {
			// Only then: with nothing to take back the browser closes the window.
			event.preventDefault();
			enter(query === "" ? undefined : vaultId);
		}
	};
	const lock = async () => {
		if (accountId === null) return;
		try {
			await runtime.lock(accountId);
		} catch (error) {
			toast.error(errorText(error));
		}
	};
	const vault = vaultId === undefined ? undefined : vaultById.get(vaultId);

	return (
		<main className="flex min-h-145 flex-col">
			<header className="sticky top-0 z-1 flex items-center gap-2.5 bg-page px-4 pt-3 pb-2.5">
				<SearchField
					autoFocus
					value={query}
					onChange={search}
					onClear={query ? () => search("") : undefined}
					onKeyDown={onKeyDown}
					placeholder={m.search_ask()}
					aria-label={m.search_ask()}
					className="h-10"
				/>
				<Avatar name={name} className="size-9" />
			</header>
			<div className="flex flex-1 flex-col px-4 pb-4 [&>*]:shrink-0">
				{vault && (
					<div className="flex items-center gap-2 px-1 pt-1 pb-2.5">
						<IconButton label={m.ui_back()} onClick={() => enter(undefined)}>
							<IconChevronLeft />
						</IconButton>
						<VaultSign vault={vault} look="tile" />
						<b className="truncate font-medium">{vault.name}</b>
					</div>
				)}
				{state === "loading" ? (
					<div className="grid flex-1 animate-late place-items-center text-ink-quiet">
						<Spinner className="size-5" />
					</div>
				) : (
					parts.map((part) => (
						<PartOf key={part.key} part={part}>
							{part.kind === "items" && (
								<Sheet>
									{part.items.map((item) => (
										<Entry
											key={item.id}
											item={item}
											query={query}
											belongsHere={part.isHere}
											detail={part.isHere && start.addressOf(item)}
											isOpen={item.id === shownId}
											isChosen={rows[chosen] === item.id}
											onToggle={() => press(item.id)}
										/>
									))}
								</Sheet>
							)}
							{part.kind === "vaults" && (
								<Sheet className="mb-2.5">
									{part.vaults.map((vault) => (
										<VaultDoor
											key={vault.id}
											vault={vault}
											query={query}
											isChosen={rows[chosen] === `vault:${vault.id}`}
											onEnter={() => enter(vault.id)}
										/>
									))}
								</Sheet>
							)}
						</PartOf>
					))
				)}
			</div>
			<footer className="sticky bottom-0 z-1 flex justify-end border-t bg-page px-3 py-1.5">
				<IconButton label={m.window_lock()} onClick={() => void lock()}>
					<IconLock />
				</IconButton>
			</footer>
		</main>
	);
}

function PartOf({ part, children }: { part: Part; children: ReactNode }) {
	if (part.kind === "heading") return <Heading>{part.children}</Heading>;
	return part.kind === "place" ? part.children : children;
}

function VaultDoor({
	vault,
	query,
	isChosen,
	onEnter,
}: {
	vault: RuntimeVaultOption;
	query: string;
	isChosen: boolean;
	onEnter: () => void;
}) {
	const { m } = useI18n();
	const { items } = useItems();
	const count = items.filter((item) => item.vaultId === vault.id).length;
	return (
		<li className="not-first:border-t">
			<button
				type="button"
				onClick={onEnter}
				data-chosen={isChosen || undefined}
				className="flex min-h-13 w-full items-center gap-3 px-3 text-left hover:bg-hover data-chosen:bg-hover"
			>
				<VaultSign vault={vault} look="tile" />
				<span className="min-w-0 flex-1">
					<span className="block truncate font-medium">
						<FoundText query={query}>{vault.name}</FoundText>
					</span>
					<span className="block text-ink-soft text-small">
						{count === 1
							? m.window_vault_count_one()
							: m.window_vault_count({ count })}
					</span>
				</span>
				<IconChevronRight className="text-ink-quiet" />
			</button>
		</li>
	);
}

/** Before anybody types: what belongs to the page below, and what was used last. */
function useStart(
	page: PageBelow | null,
	showsAll: boolean,
	showAll: () => void,
) {
	const { m } = useI18n();
	const { listedItems, items } = useItems();
	const byId = new Map(listedItems.map((item) => [item.id, item]));
	const logins = page?.found.logins ?? [];
	const here = logins.flatMap(({ itemId }) => byId.get(itemId) ?? []);
	const shown =
		here.length > MANY_HERE && !showsAll ? here.slice(0, FIRST_HERE) : here;
	const recent = listedItems
		.filter((item) => item.lastUsedAt !== null && !here.includes(item))
		.sort((a, b) => latestFirst(a.lastUsedAt, b.lastUsedAt))
		.slice(0, MOST_RECENT);
	const similar = page?.found.similar;
	const place = (key: string, children: ReactNode): Part => ({
		kind: "place",
		key,
		children,
	});
	const parts: Part[] = [];
	if (items.length === 0)
		parts.push(
			place(
				"empty",
				<Nothing title={m.window_empty_title()}>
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
					host={hostOf(page.host)}
				/>,
			),
		);
	else if (page && here.length > 0) {
		parts.push({
			kind: "heading",
			key: "for-page",
			children: m.window_for_page({ host: page.host }),
		});
		if (logins.some(({ losesEncryption }) => losesEncryption))
			parts.push(place("http", <NoEncryption />));
		parts.push({ kind: "items", key: "here", items: shown, isHere: true });
		if (shown.length < here.length)
			parts.push(
				place(
					"all",
					<Button variant="quiet" onClick={showAll} className="mt-1">
						<IconChevronDown />
						{m.window_all_for_page({ count: here.length })}
					</Button>,
				),
			);
	} else if (page)
		parts.push(
			place(
				"nothing",
				<Nothing title={m.window_nothing_title()}>
					{m.window_nothing_text({ host: page.host })}
				</Nothing>,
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
		/** Only where it is not the address of the page itself. */
		addressOf: (item: Item): string | undefined => {
			const login = logins.find(({ itemId }) => itemId === item.id);
			if (login === undefined || login.isExact) return undefined;
			return [hostOf(login.address), login.userName]
				.filter(Boolean)
				.join(" · ");
		},
	};
}

/** Vaults first: whoever types a customer wants the customer. Inside a Vault only what is in it. */
function useFound(query: string, vaultId: string | undefined): Part[] {
	const { m } = useI18n();
	const { listedItems, sortedVaults, vaultById } = useItems();
	const search = useMemo(
		() =>
			new ItemSearch(listedItems, {
				usedAt: ({ lastUsedAt }) => lastUsedAt,
				vaultName: (item) => vaultById.get(item.vaultId)?.name ?? "",
				kindName: (item) => kindName[item.category](m),
			}),
		[listedItems, vaultById, m],
	);
	const isShort = query.trim().length < 2;
	const { vaultIds: named, rest } = readShortForm(query, sortedVaults);
	const vaults =
		vaultId !== undefined || isShort
			? []
			: sortedVaults
					.filter(({ id, name }) => named.has(id) || fits(name, query))
					.slice(0, MOST_VAULTS);
	const hits =
		vaultId !== undefined
			? search.find(query, new Set([vaultId]))
			: named.size > 0
				? search.find(rest, named)
				: search.find(query);
	const items = hits.slice(0, MOST_FOUND).map(({ item }) => item);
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

const Nothing = ({
	title,
	children,
}: {
	title: string;
	children: ReactNode;
}) => (
	<section className="px-6 pt-10 pb-8 text-center">
		<h2 className="text-balance font-semibold text-lead">{title}</h2>
		<p className="mt-1 text-pretty text-ink-soft text-small [overflow-wrap:anywhere]">
			{children}
		</p>
	</section>
);

function NoEncryption() {
	const { m } = useI18n();
	return (
		<div
			role="alert"
			className="mb-2.5 flex gap-2.5 rounded-in bg-quiet px-3 py-2.5 text-small"
		>
			<IconTriangleAlert className="mt-0.5 size-4 shrink-0 text-symbol" />
			<div>
				<b className="font-medium">{m.window_http_title()}</b>
				<p className="text-ink-soft">{m.window_http_text()}</p>
			</div>
		</div>
	);
}

/** Bittery cannot know whether it is a fake. Both addresses stand below each other. */
function SimilarPage({
	login,
	isSuspicious,
	host,
}: {
	login: LoginForPage;
	isSuspicious: boolean;
	host: string;
}) {
	const { m } = useI18n();
	const savedHost = hostOf(login.address);
	const line = "grid grid-cols-[6.5rem_minmax(0,1fr)] text-small leading-6";
	return (
		<section
			role={isSuspicious ? "alert" : undefined}
			data-testid="similar-page"
			className="mt-1 rounded-box bg-paper p-3 shadow-paper dark:bg-key dark:shadow-key"
		>
			<h2 className="flex items-center gap-2 font-semibold text-value">
				{isSuspicious && (
					<IconTriangleAlert className="size-4.5 text-danger-ink" />
				)}
				{isSuspicious ? m.window_fake_title() : m.window_other_title()}
			</h2>
			<dl className="mt-2 [&_dd]:font-medium [&_dd]:[overflow-wrap:anywhere] [&_dt]:text-ink-soft">
				<div className={line}>
					<dt>{m.window_saved_for()}</dt>
					<dd>{savedHost}</dd>
				</div>
				<div className={line}>
					<dt>{m.window_shown_is()}</dt>
					<dd>
						<Difference shown={host} saved={savedHost} />
					</dd>
				</div>
			</dl>
			{isSuspicious && (
				<p className="mt-1 text-ink-soft text-small">
					{m.window_fake_text({ title: login.title })}
				</p>
			)}
			<Button
				variant={isSuspicious ? "main" : "normal"}
				size="big"
				className="mt-2.5"
				onClick={() => openWebsite(login.address)}
			>
				{m.window_real_page()}
			</Button>
		</section>
	);
}

function Difference({ shown, saved }: { shown: string; saved: string }) {
	const [before, other, after] = differenceOf(shown, saved);
	return (
		<>
			{before}
			<mark className="bg-transparent text-danger-ink">{other}</mark>
			{after}
		</>
	);
}

function hostOf(address: string): string {
	try {
		return new URL(address.includes("://") ? address : `https://${address}`)
			.hostname;
	} catch {
		return address;
	}
}
