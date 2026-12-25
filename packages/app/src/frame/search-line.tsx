import { useI18n } from "@bittery/i18n/react";
import {
	isLayerOpen,
	matches,
	SearchField,
	Shortcut,
	spokenShortcut,
	useEscape,
} from "@bittery/ui";
import { useLocation } from "@tanstack/react-router";
import {
	type KeyboardEvent,
	type RefObject,
	useEffect,
	useEffectEvent,
} from "react";
import { useFieldTravel } from "../outside/field-travel";
import { HITS, type ResultKeys } from "../search/search-results";

/** What somebody looks for. `null` means that nobody is searching and the page is there. */
export type Query = string | null;

/**
 * The search stands on every page in the same place. ⌘K leads here and shows what can be done. A single
 * letter does not, because speech control and the browser itself need those.
 */
export function SearchLine({
	input,
	query,
	onChange,
	keys,
	vaultName,
	onDown,
}: {
	input: RefObject<HTMLInputElement | null>;
	query: Query;
	onChange: (query: Query) => void;
	keys: RefObject<ResultKeys | null>;
	/** The search begins there. */
	vaultName: string | undefined;
	/** Into the first row of the page. */
	onDown: () => void;
}) {
	const { m } = useI18n();
	const isSearching = query !== null;
	const isOnTeam =
		useLocation({ select: ({ pathname }) => pathname }) === "/team";
	// Whoever has just unlocked looks for something. On the phone the keyboard would hide the list.
	useFieldTravel(
		"search",
		() => input.current?.parentElement,
		() => {
			if (!matches("phone")) input.current?.focus({ preventScroll: true });
		},
	);
	useEscape(isSearching, () => {
		onChange(null);
		input.current?.focus();
	});
	const onShortcut = useEffectEvent((event: globalThis.KeyboardEvent) => {
		if (event.key.toLowerCase() !== "k" || event.metaKey === event.ctrlKey)
			return;
		if (event.altKey || event.shiftKey || event.isComposing) return;
		if (event.defaultPrevented || isLayerOpen()) return;
		// A card covers the search on the phone.
		if (matches("phone") && document.querySelector("[data-card]")) return;
		event.preventDefault();
		input.current?.focus();
		onChange(query === "" ? null : "");
	});
	useEffect(() => {
		const listener = (event: globalThis.KeyboardEvent) => onShortcut(event);
		addEventListener("keydown", listener);
		return () => removeEventListener("keydown", listener);
	}, []);

	const onKeyDown = (event: KeyboardEvent) => {
		const step =
			event.key === "ArrowDown" ? 1 : event.key === "ArrowUp" ? -1 : 0;
		if (step !== 0) {
			event.preventDefault();
			if (isSearching) keys.current?.move(step);
			else if (step === 1) onDown();
		} else if (event.key === "Enter" && isSearching) {
			event.preventDefault();
			if (event.metaKey || event.ctrlKey) keys.current?.copy();
			else keys.current?.open();
		} else if (event.key === "Escape" && !isSearching) input.current?.blur();
	};

	return (
		<search className="app-search">
			<SearchField
				ref={input}
				role="combobox"
				aria-expanded={isSearching}
				aria-haspopup="grid"
				aria-controls={HITS}
				aria-keyshortcuts={spokenShortcut("⌘K")}
				aria-label={m.search()}
				placeholder={
					vaultName
						? m.search_in_vault({ vault: vaultName })
						: isOnTeam
							? m.search_ask_team()
							: m.search_ask()
				}
				value={query ?? ""}
				onChange={(next) => onChange(next === "" ? null : next)}
				onKeyDown={onKeyDown}
				onClear={isSearching ? () => onChange(null) : undefined}
				hint={<Shortcut keys="⌘K" />}
			/>
		</search>
	);
}
