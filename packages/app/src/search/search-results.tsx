import { formatNumber } from "@bittery/i18n/format/browser";
import { useI18n } from "@bittery/i18n/react";
import {
	announce,
	Button,
	CardList,
	cn,
	hitId,
	QuietPlace,
	Shortcut,
} from "@bittery/ui";
import { IconPlus, IconSearch } from "@bittery/ui/icons";
import { useNavigate } from "@tanstack/react-router";
import {
	type RefObject,
	useDeferredValue,
	useEffect,
	useEffectEvent,
	useImperativeHandle,
	useLayoutEffect,
	useRef,
	useState,
} from "react";
import { useCopy } from "../items/copying";
import { useItemActions } from "../items/item-actions";
import { useItemCards } from "../items/item-card";
import { useItems } from "../items/items-provider";
import { type Step, stepLabel, stepsOf } from "../items/steps";
import { ResultRow } from "./result-row";
import { type Entry, useSections } from "./sections";

/** The hits, for the field that they belong to. */
export const HITS = "hits";

/** What the keys in the search field do with the results. */
export interface ResultKeys {
	move: (step: 1 | -1) => void;
	open: () => void;
	copy: () => void;
}

/** What stands in place of the page while somebody types. The first hit is chosen. */
export function SearchResults({
	query: typed,
	vaultId,
	keys,
	field,
	onLeave,
	onLeaveTop,
}: {
	query: string;
	/** The search begins in the Vault on the page. */
	vaultId: string | undefined;
	keys: RefObject<ResultKeys | null>;
	/** Where somebody types. The focus stays there. */
	field: RefObject<HTMLInputElement | null>;
	/** Somebody went to a place or did something. */
	onLeave: () => void;
	onLeaveTop: () => void;
}) {
	const { m } = useI18n();
	// Letters appear at once, the results when there is time.
	const query = useDeferredValue(typed.trim());
	const { sections, isGuess, marked, widen } = useSections(query, vaultId);
	const entries = sections.flatMap((section) => section.entries);
	const run = useRun(onLeave);
	const { openId, view, open, close, cardOf } = useItemCards();
	const { copyStep } = useCopy();
	const [selection, setSelection] = useState({
		query,
		index: 0,
		isByKeys: false,
	});
	const index =
		selection.query === query
			? Math.min(selection.index, entries.length - 1)
			: 0;
	const selected = entries[index];
	const box = useRef<HTMLDivElement>(null);
	const select = (next: number, isByKeys = false) =>
		setSelection({ query, index: next, isByKeys });

	const activate = (entry: Entry) => {
		if (entry.kind === "item")
			return entry.id === openId ? close() : open(entry.id);
		if (entry.kind === "elsewhere") return widen();
		run(entry);
	};
	const copy = (entry: Entry) => {
		if (entry.kind !== "item") return;
		const { item } = entry;
		const steps = stepsOf(item);
		const step = steps.find(({ name }) => name === "password") ?? steps[0];
		if (step) void copyStep(item, step);
	};
	const press = useKeyForHits(typed.trim(), query, (key) => {
		if (!selected) return;
		if (key === "open") activate(selected);
		else copy(selected);
	});
	useImperativeHandle(keys, () => ({
		move: (step) => {
			const next = Math.max(0, Math.min(entries.length - 1, index + step));
			select(next, true);
			box.current
				?.querySelectorAll("[data-entry]")
				[next]?.scrollIntoView({ block: "nearest" });
		},
		open: () => press("open"),
		copy: () => press("copy"),
	}));

	const hits = entries.filter(({ kind }) => kind === "item").length;
	const found =
		hits + sections.reduce((sum, { more = 0 }) => sum + Math.max(0, more), 0);
	useEffect(() => {
		if (!query) return;
		const count = formatNumber(found);
		announce(
			found === 1
				? m.search_found_one()
				: found > hits
					? m.search_found_first({ count, shown: formatNumber(hits) })
					: m.search_found({ count }),
		);
	}, [query, hits, found, m]);
	// Somebody has made a new Item from here and given it another name. It opens on the page.
	const leaveIfNoHit = useEffectEvent((itemId: string) => {
		if (!entries.some(({ id }) => id === itemId)) onLeave();
	});
	/** The card that was open when the search began only closes a moment later. */
	const wasOpen = useRef(openId);
	useEffect(() => {
		if (openId !== null && openId !== wasOpen.current) leaveIfNoHit(openId);
		wasOpen.current = openId;
	}, [openId]);
	const markedId = openId === null && selected ? hitId(selected.id) : null;
	useEffect(() => {
		const input = field.current;
		if (!input || markedId === null) return;
		input.setAttribute("aria-activedescendant", markedId);
		return () => input.removeAttribute("aria-activedescendant");
	}, [field, markedId]);

	if (entries.length === 0) return <NothingFound query={query} />;

	return (
		<CardList
			openId={openId}
			view={view}
			onClose={close}
			onLeaveTop={onLeaveTop}
		>
			{/* biome-ignore lint/a11y/useSemanticElements: a row opens into a card, and no table can do that */}
			<div
				ref={box}
				id={HITS}
				role="grid"
				aria-label={m.search_hits()}
				className="relative isolate pt-0.5"
				onMouseMove={(event) => {
					// The pointer chooses too, but only when it really moves.
					if (openId || (!event.movementX && !event.movementY)) return;
					const row = (event.target as Element).closest("[data-entry]");
					const at = row
						? [
								...(box.current?.querySelectorAll("[data-entry]") ?? []),
							].indexOf(row)
						: -1;
					if (at >= 0 && at !== index) select(at);
				}}
			>
				{sections.map((section) => (
					// biome-ignore lint/a11y/useSemanticElements: it is a part of the grid above
					<section
						key={section.title ?? "elsewhere"}
						role="rowgroup"
						aria-label={section.title ?? undefined}
						className="mt-5 first:mt-2.5"
					>
						{section.title && (
							<p
								aria-hidden
								data-moves
								className="steps-back mb-1.5 flex h-6 items-center px-inset font-medium text-ink-quiet text-tiny tracking-normal"
							>
								{section.title}
							</p>
						)}
						<ul role="presentation">
							{section.entries.map((entry) => (
								<ResultRow
									key={entry.id}
									entry={entry}
									query={entry.kind === "item" ? marked : query}
									isSelected={entry === selected && openId === null}
									isBest={entry === entries[0] && query !== "" && !isGuess}
									card={entry.kind === "item" ? cardOf(entry.item) : null}
									onOpenItem={open}
									onActivate={() => activate(entry)}
								/>
							))}
						</ul>
						{section.more !== undefined && section.more > 0 && (
							<p className="px-inset pt-3 text-ink-soft">
								{m.search_more({ count: section.more })}
							</p>
						)}
					</section>
				))}
				{openId === null && (
					<Highlight
						at={`${query}:${index}`}
						isByKeys={selection.query === query && selection.isByKeys}
					/>
				)}
				{isGuess ? (
					<div className="flex px-inset pt-4 phone:*:flex-auto">
						<MakeNew query={query} />
					</div>
				) : (
					<KeyHints
						steps={
							openId === null && selected?.kind === "item"
								? stepsOf(selected.item)
								: []
						}
					/>
				)}
			</div>
		</CardList>
	);
}

function useRun(onLeave: () => void) {
	const navigate = useNavigate();
	const { restore } = useItemActions();
	const { tagAddresses } = useItems();
	return (entry: Exclude<Entry, { kind: "item" | "elsewhere" }>) => {
		onLeave();
		switch (entry.kind) {
			case "vault":
				return void navigate({
					to: "/vaults/$vaultId",
					params: { vaultId: entry.vault.id },
				});
			case "tag":
				return void navigate({
					to: "/vaults/tag/$tagId",
					params: { tagId: tagAddresses.wordFor(entry.tag) },
				});
			case "person":
				return void navigate({
					to: "/team",
					search: { person: entry.person.userId },
				});
			case "command":
				return entry.command.run();
			case "deleted":
				if (!entry.canRestore) return void navigate({ to: "/vaults/trash" });
				return void restore(entry.item).then((isBack) => {
					if (isBack)
						void navigate({
							to: "/vaults",
							search: { itemId: entry.item.id },
						});
				});
		}
	};
}

type HitKey = "open" | "copy";

/**
 * Whoever types fast presses Enter before the hits are there. What still stands on the page belongs to
 * an earlier word, so the key waits until the hits are the ones for this word.
 */
function useKeyForHits(
	typed: string,
	shown: string,
	act: (key: HitKey) => void,
) {
	const [waiting, setWaiting] = useState<{ key: HitKey; for: string } | null>(
		null,
	);
	const actNow = useEffectEvent(act);
	useEffect(() => {
		if (!waiting || (typed === waiting.for && shown !== typed)) return;
		setWaiting(null);
		if (shown === waiting.for) actNow(waiting.key);
	}, [waiting, typed, shown]);
	return (key: HitKey) =>
		typed === shown ? act(key) : setWaiting({ key, for: typed });
}

/** The surface behind the chosen hit. It glides from one to the next. */
function Highlight({
	at,
	isByKeys,
}: {
	/** Changes whenever another row is chosen. */
	at: string;
	/** Then it looks like the focus, which stays in the field. */
	isByKeys: boolean;
}) {
	const surface = useRef<HTMLDivElement>(null);
	// biome-ignore lint/correctness/useExhaustiveDependencies: `at` says that another row is chosen
	useLayoutEffect(() => {
		const element = surface.current;
		const box = element?.parentElement;
		if (!element || !box) return;
		const row = box.querySelector<HTMLElement>("[data-selected]");
		element.style.opacity = row ? "1" : "0";
		if (!row) return;
		const top =
			row.getBoundingClientRect().top - box.getBoundingClientRect().top;
		element.style.height = `${row.offsetHeight}px`;
		element.style.transform = `translateY(${top}px)`;
	}, [at]);
	return (
		<div
			ref={surface}
			aria-hidden
			className={cn(
				"absolute inset-x-0 top-0 -z-1 rounded-in bg-key transition-[transform,opacity] ease-move",
				isByKeys ? "shadow-ring" : "shadow-key phone:hidden",
			)}
		/>
	);
}

/** What the keys do with the marked hit. */
function KeyHints({ steps }: { steps: readonly Step[] }) {
	const { m } = useI18n();
	const hints: [string[], string][] = [
		[["↑", "↓"], m.search_key_choose()],
		[["↵"], m.search_key_open()],
		...steps.flatMap(({ name, keys }): [string[], string][] =>
			keys ? [[[keys], stepLabel(name)]] : [],
		),
		[["esc"], m.search_key_back()],
	];
	return (
		<p
			aria-hidden
			data-testid="search-keys"
			className="mt-4 flex items-center gap-4 px-inset text-ink-quiet text-tiny tracking-normal phone:hidden"
		>
			{hints.map(([keys, word]) => (
				<span key={word} className="inline-flex items-center gap-1.5">
					{keys.map((key) => (
						<Shortcut key={key} keys={key} />
					))}
					{word}
				</span>
			))}
		</p>
	);
}

function NothingFound({ query }: { query: string }) {
	const { m } = useI18n();
	return (
		<QuietPlace
			sign={<IconSearch />}
			title={m.search_nothing({ query })}
			actions={<MakeNew query={query} isMain />}
		>
			{m.search_nothing_text()}
		</QuietPlace>
	);
}

function MakeNew({ query, isMain }: { query: string; isMain?: boolean }) {
	const { m } = useI18n();
	const { create } = useItemActions();
	return (
		<Button
			variant={isMain ? "main" : "normal"}
			size="big"
			onClick={() => create(query.charAt(0).toUpperCase() + query.slice(1))}
		>
			<IconPlus />
			{m.search_make({ query })}
		</Button>
	);
}
