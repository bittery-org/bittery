import {
	type Item,
	ItemSearch,
	kindName,
	labelOf,
	lastCopied,
	latestFirst,
	NewAddressNotice,
	NothingHereYet,
	OfflineLine,
	readShortForm,
	useCopyKeys,
	useHasNothingYet,
	useItems,
	usePlatform,
	VaultSign,
} from "@bittery/app/for-extension";
import type { RuntimeVaultOption } from "@bittery/client-runtime/presentation";
import {
	useRuntimeClient,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import {
	Avatar,
	Button,
	FoundText,
	fits,
	IconButton,
	MenuItem,
	SearchField,
	Spinner,
	toast,
} from "@bittery/ui";
import {
	IconArrowUpRight,
	IconChevronDown,
	IconChevronLeft,
	IconChevronRight,
	IconLock,
	IconPlus,
	IconRefresh,
	IconSettings,
} from "@bittery/ui/icons";
import {
	type KeyboardEvent,
	type ReactNode,
	useEffect,
	useMemo,
	useRef,
	useState,
} from "react";
import { useI18n } from "@/providers/i18n-provider";
import { AccountMenu } from "./account-menu";
import { tellApp } from "./app";
import { attempt } from "./attempt";
import { Entry } from "./entry";
import { Heading, Sheet } from "./frame";
import {
	fillIn,
	givesTo,
	hasFieldsFor,
	hostOf,
	openWebsite,
	type PageBelow,
	pointAtFields,
} from "./page";
import { SimilarPage } from "./warnings";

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

export function Home({
	name,
	page,
	onNew,
	onEdit,
	onMakePassword,
	onSettings,
	onAddAccount,
}: {
	name: string;
	page: PageBelow | null;
	/** Into the Vault that somebody is looking at, if there is one. */
	onNew: (vaultId?: string) => void;
	onEdit: (item: Item) => void;
	onMakePassword: () => void;
	onSettings: () => void;
	onAddAccount: () => void;
}) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const { listedItems, state, vaultById } = useItems();
	const { serverUrl } = usePlatform();
	const [query, setQuery] = useState("");
	const [vaultId, setVaultId] = useState<string>();
	const [openId, setOpenId] = useState<string | null>();
	const [chosen, setChosen] = useState(-1);
	const [showsAll, setShowsAll] = useState(false);
	const isSearching = query.trim() !== "" || vaultId !== undefined;
	const found = useFound(query, vaultId);
	const start = useStart(
		page,
		showsAll,
		() => setShowsAll(true),
		() => onNew(),
	);
	const input = useRef<HTMLInputElement>(null);
	useEffect(() => input.current?.focus(), []);
	const hasNothingYet = useHasNothingYet();
	const parts = hasNothingYet ? [] : isSearching ? found : start.parts;
	const rows = parts.flatMap((part) =>
		part.kind === "items"
			? part.items.map(({ id }) => id)
			: part.kind === "vaults"
				? part.vaults.map(({ id }) => `vault:${id}`)
				: [],
	);
	// Whoever copies wants the next value. A single Login for this page is the answer.
	const [copiedId] = useState(() => lastCopied()?.itemId ?? "");
	const firstId = rows.includes(copiedId) ? copiedId : start.onlyId;
	const shownId = openId === undefined && !isSearching ? firstId : openId;
	useCopyKeys(rows[chosen] ?? shownId ?? null);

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
	const wishFor = (
		{ tabId, address }: PageBelow,
		item: Item,
		isForeign: boolean,
	) => {
		const { origin } = new URL(address);
		const { accountId, id: itemId } = item;
		const only = givesTo(page, item);
		return { tabId, origin, accountId, itemId, isForeign, only };
	};
	const fill = async (item: Item, isForeign: boolean): Promise<boolean> => {
		if (page === null) return false;
		const wish = wishFor(page, item, isForeign);
		const isFilled = await fillIn(wish).catch(() => false);
		if (!isFilled) toast.error(m.window_fill_nothing());
		return isFilled;
	};
	const point = async (item: Item) => {
		if (page === null || item.category !== "login") return;
		const values = [
			...(item.username ? (["userName"] as const) : []),
			...(item.password ? (["password"] as const) : []),
		];
		await pointAtFields(wishFor(page, item, false), values);
		window.close();
	};
	const fillAndClose = async (item: Item) => {
		if (await fill(item, false)) window.close();
	};
	const press = (row: string | undefined) => {
		if (row?.startsWith("vault:")) return enter(row.slice("vault:".length));
		if (!row) return;
		setOpenId(row === shownId ? null : row);
		setChosen(rows.indexOf(row));
	};
	const onKeyDown = (event: KeyboardEvent) => {
		if (event.key === "ArrowDown" || event.key === "ArrowUp") {
			event.preventDefault();
			const next = chosen + (event.key === "ArrowDown" ? 1 : -1);
			setChosen(Math.max(0, Math.min(rows.length - 1, next)));
		} else if (event.key === "Enter") {
			event.preventDefault();
			// Held down it would go on by itself.
			if (event.repeat) return;
			const row = rows[Math.max(0, chosen)];
			const item = listedItems.find(({ id }) => id === row);
			const login = item && start.loginOf(item);
			// Whoever searched sees first what it is. Of a card or a person they read what goes over.
			const isClear = !isSearching && login;
			const isMeant = login !== undefined || item?.category !== "login";
			if (login?.losesEncryption) {
				// The button stands below the warning, and only there somebody says yes.
				if (row !== shownId) press(row);
				else document.querySelector<HTMLElement>("[data-fill]")?.focus();
			} else if (
				item &&
				isMeant &&
				hasFieldsFor(page, item) &&
				(isClear || row === shownId)
			)
				void fillAndClose(item);
			else press(row);
		} else if (event.key === "Escape" && isSearching) {
			// Only then: with nothing to take back the browser closes the window.
			event.preventDefault();
			enter(query === "" ? undefined : vaultId);
		}
	};
	/** Every open Account of this browser, as in the other apps. */
	const lock = () => {
		for (const { accountId, access } of runtime.session().getSnapshot()
			.accounts)
			if (access === "unlocked") void attempt(() => runtime.lock(accountId));
		void tellApp({ type: "lock" });
	};
	const vault = vaultId === undefined ? undefined : vaultById.get(vaultId);

	return (
		<main className="flex min-h-145 flex-col">
			<header className="sticky top-0 z-1 flex items-center gap-2.5 bg-page px-4 pt-3 pb-2.5">
				<SearchField
					ref={input}
					role="combobox"
					aria-expanded={rows.length > 0}
					aria-haspopup="grid"
					aria-controls="results"
					aria-activedescendant={rows[chosen]}
					value={query}
					onChange={search}
					onClear={query ? () => search("") : undefined}
					onKeyDown={onKeyDown}
					placeholder={m.search_ask()}
					aria-label={m.search_ask()}
					className="h-10"
				/>
				<AccountMenu
					trigger={<Avatar name={name} className="size-9" />}
					onAdd={onAddAccount}
				>
					<MenuItem onClick={onSettings}>
						<IconSettings />
						{m.settings()}
					</MenuItem>
					<MenuItem onClick={() => openWebsite(serverUrl)}>
						<IconArrowUpRight />
						{m.window_open_in_bittery()}
					</MenuItem>
				</AccountMenu>
			</header>
			{/* biome-ignore lint/a11y/useSemanticElements: a row opens here, and no table can do that */}
			<div
				id="results"
				role="grid"
				aria-label={m.search_hits()}
				className="isolate flex flex-1 flex-col px-4 pb-4 [&>*]:shrink-0"
			>
				<NewAddressNotice />
				{hasNothingYet ? <NothingHereYet /> : <OfflineLine />}
				{vault && (
					<div className="flex items-center gap-2 px-1 pt-1 pb-2.5">
						<IconButton label={m.ui_back()} onClick={() => enter(undefined)}>
							<IconChevronLeft />
						</IconButton>
						<VaultSign vault={vault} look="tile" />
						<b className="truncate font-medium">{vault.name}</b>
					</div>
				)}
				{state === "loading" && !hasNothingYet ? (
					<div className="grid flex-1 animate-late place-items-center text-ink-quiet">
						<Spinner className="size-5" />
					</div>
				) : (
					parts.map((part) => (
						<PartOf key={part.key} part={part}>
							{part.kind === "items" && (
								<Sheet role="rowgroup">
									{part.items.map((item) => (
										<Entry
											key={item.id}
											item={item}
											query={query}
											login={start.loginOf(item)}
											savedFor={start.besideOf(item)?.address}
											page={page}
											onFill={fill}
											onPoint={point}
											onEdit={onEdit}
											detail={part.isHere ? start.addressOf(item) : undefined}
											isOpen={item.id === shownId}
											isChosen={rows[chosen] === item.id}
											onToggle={() => press(item.id)}
										/>
									))}
								</Sheet>
							)}
							{part.kind === "vaults" && (
								<Sheet role="rowgroup" className="mb-2.5">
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
			<footer className="sticky bottom-0 z-1 flex items-center border-t bg-page px-3 py-1.5">
				<Button variant="quiet" onClick={() => onNew(vaultId)}>
					<IconPlus />
					{m.window_new()}
				</Button>
				<Button variant="quiet" onClick={onMakePassword} className="mr-auto">
					<IconRefresh />
					{m.window_generator()}
				</Button>
				<IconButton label={m.window_lock()} onClick={lock}>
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
	const row = useRef<HTMLButtonElement>(null);
	useEffect(() => {
		if (isChosen) row.current?.scrollIntoView({ block: "nearest" });
	}, [isChosen]);
	return (
		// biome-ignore lint/a11y/useFocusableInteractive: the focus stays in the search field
		// biome-ignore lint/a11y/useSemanticElements: a row opens here, and no table can do that
		<li
			id={`vault:${vault.id}`}
			// biome-ignore lint/a11y/noNoninteractiveElementToInteractiveRole: the same
			role="row"
			aria-selected={isChosen}
			className="not-first:border-t"
		>
			<button
				ref={row}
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
	createLogin: () => void,
) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const { accounts, accountId } = useRuntimeSession();
	const { listedItems, items } = useItems();
	const byId = new Map(listedItems.map((item) => [item.id, item]));
	const logins = page?.found.logins ?? [];
	const here = logins.flatMap(({ itemId }) => byId.get(itemId) ?? []);
	const shown =
		here.length > MANY_HERE && !showsAll ? here.slice(0, FIRST_HERE) : here;
	const usedLast = [...listedItems].sort((a, b) =>
		latestFirst(a.lastUsedAt, b.lastUsedAt),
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
	const sameHost = page?.found.sameHost ?? [];
	const beside = sameHost.flatMap(({ itemId }) => byId.get(itemId) ?? []);
	const recent = usedLast
		.filter(
			(item) =>
				item.lastUsedAt !== null &&
				![...here, ...beside, ...people, ...cards].includes(item),
		)
		.slice(0, MOST_RECENT);
	const similar = page?.found.similar;
	/** Core looks into every open Account, and the window shows one. */
	const elsewhere = accounts.filter(
		(it) =>
			it.accountId !== accountId &&
			logins.some((login) => login.accountId === it.accountId),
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
				<Nothing title={m.window_empty_title()}>
					{m.window_empty_text()}
					<Button
						variant="main"
						size="big"
						onClick={createLogin}
						className="mt-4 w-full"
					>
						<IconPlus />
						{m.window_new_login()}
					</Button>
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
					<Button variant="quiet" onClick={showAll} className="mt-1">
						<IconChevronDown />
						{m.window_all_for_page({ count: here.length })}
					</Button>,
				),
			);
	} else if (page && !isAnyHere)
		parts.push(
			place(
				"nothing",
				<Nothing title={m.window_nothing_title()}>
					{m.window_nothing_text({ host: page.host })}
					<Button onClick={createLogin} className="mx-auto mt-3 flex">
						<IconPlus />
						{m.window_new_login()}
					</Button>
				</Nothing>,
			),
		);
	if (elsewhere.length > 0)
		parts.push(
			place(
				"elsewhere",
				<div className="mt-1 flex flex-wrap justify-center">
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
		/** What it was saved for, where that is another service of the same computer. */
		besideOf: (item: Item) => sameHost.find((it) => it.itemId === item.id),
		loginOf: (item: Item) => logins.find(({ itemId }) => itemId === item.id),
		/** Only where it is not the address of the page itself. */
		addressOf: (item: Item): string | undefined => {
			const login = [...logins, ...sameHost].find(
				({ itemId }) => itemId === item.id,
			);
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
		<div className="mt-1 text-pretty text-ink-soft text-small [overflow-wrap:anywhere]">
			{children}
		</div>
	</section>
);
