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
	cn,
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
import { EnterSign, RowWords, rowLine, rowLook } from "@/look/row";
import { surface } from "@/look/surface";
import { AccountMenu } from "./account-menu";
import { tellApp } from "./app";
import { attempt } from "./attempt";
import { Entry } from "./entry";
import { Foot, Heading } from "./frame";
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

	/** Enter takes this one, also before anybody has used the arrows. */
	const next =
		chosen < 0 && !isSearching && start.isLogin(rows[0]) && shownId !== rows[0]
			? rows[0]
			: rows[chosen];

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
		<main className="ground flex min-h-145 flex-col">
			<header className="ground sticky top-0 z-2 flex items-center gap-2.5 px-3 pt-3">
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
					className="text-value [--spacing-tile:1.25rem]"
				/>
				<AccountMenu
					trigger={<Avatar name={name} className="text-tiny" />}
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
				className="isolate flex flex-1 flex-col pb-4 [&>*]:shrink-0"
			>
				<div className="px-3 pt-3 empty:hidden [&:not(:has(button))]:contents">
					<NewAddressNotice />
				</div>
				{hasNothingYet ? (
					<div className="px-7 pt-10">
						<NothingHereYet />
					</div>
				) : (
					<div className="px-3.5 pt-3 leading-4.5 empty:hidden [&_p]:m-0 [&_p]:items-start">
						<OfflineLine />
					</div>
				)}
				{vault && (
					<div className="flex items-center gap-mid px-3 pt-3 pb-1">
						<IconButton label={m.ui_back()} onClick={() => enter(undefined)}>
							<IconChevronLeft />
						</IconButton>
						<VaultSign vault={vault} look="tile" className="size-tile" />
						<b className="truncate font-semibold text-lead tracking-lead">
							{vault.name}
						</b>
					</div>
				)}
				<div className="flex flex-1 flex-col pt-3">
					{state === "loading" && !hasNothingYet ? (
						<div className="grid flex-1 animate-late place-items-center text-ink-quiet">
							<Spinner className="size-5" />
						</div>
					) : (
						parts.map((part) => (
							<PartOf key={part.key} part={part}>
								{part.kind === "items" && (
									<Rows
										isRaised={
											part.isHere &&
											!part.items.some(({ id }) => id === shownId)
										}
									>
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
												words={part.isHere ? start.wordsOf(item) : undefined}
												isOpen={item.id === shownId}
												isChosen={rows[chosen] === item.id}
												isNext={next === item.id}
												isHere={part.isHere}
												onToggle={() => press(item.id)}
											/>
										))}
									</Rows>
								)}
								{part.kind === "vaults" && (
									<Rows>
										{part.vaults.map((vault) => (
											<VaultDoor
												key={vault.id}
												vault={vault}
												query={query}
												isChosen={rows[chosen] === `vault:${vault.id}`}
												onEnter={() => enter(vault.id)}
											/>
										))}
									</Rows>
								)}
							</PartOf>
						))
					)}
				</div>
			</div>
			<Foot className="px-3.75 pt-1.5 pb-2 *:text-small [&>[data-slot=button]]:px-3.25">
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
			</Foot>
		</main>
	);
}

/** On the ground, or on a surface of their own if they are the answer for the page below. */
const Rows = ({
	isRaised = false,
	children,
}: {
	isRaised?: boolean;
	children: ReactNode;
}) => (
	// biome-ignore lint/a11y/useSemanticElements: a row opens here, and no table can do that
	<ul
		role="rowgroup"
		className={cn(
			"mx-3",
			isRaised ? [surface, "p-1.5 [--row-edge:0.625rem]"] : "[--row-edge:1rem]",
		)}
	>
		{children}
	</ul>
);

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
			data-row=""
			data-on={isChosen || undefined}
			className={rowLook}
		>
			<button
				ref={row}
				type="button"
				onClick={onEnter}
				className={cn(rowLine, "rounded-in")}
			>
				<VaultSign vault={vault} look="tile" className="size-tile" />
				<RowWords
					title={<FoundText query={query}>{vault.name}</FoundText>}
					note={
						count === 1
							? m.window_vault_count_one()
							: m.window_vault_count({ count })
					}
				/>
				{isChosen && <EnterSign />}
			</button>
		</li>
	);
}
