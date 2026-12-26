import {
	type Item,
	lastCopied,
	NewAddressNotice,
	NothingHereYet,
	OfflineLine,
	useCopyKeys,
	useHasNothingYet,
	useItems,
	usePlatform,
	VaultSign,
} from "@bittery/app/for-extension";
import type { RuntimeVaultOption } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import {
	Avatar,
	Button,
	FoundText,
	IconButton,
	MenuItem,
	SearchField,
	Spinner,
	toast,
} from "@bittery/ui";
import {
	IconArrowUpRight,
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
	useRef,
	useState,
} from "react";
import { AccountMenu } from "./account-menu";
import { tellApp } from "./app";
import { attempt } from "./attempt";
import { Entry } from "./entry";
import { Heading, Sheet } from "./frame";
import {
	fillIn,
	givesTo,
	hasFieldsFor,
	openWebsite,
	type PageBelow,
	pointAtFields,
} from "./page";
import { type Part, useFound, useStart } from "./results";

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
