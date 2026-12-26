import { useNavigate, useRouter, useSearch } from "@tanstack/react-router";
import { useCallback } from "react";

/** What the address says about the page: which of its rows is open. It tells nothing about the content. */
interface OpenCardSearch {
	itemId?: string;
	setting?: string;
	person?: string;
	event?: string;
}

declare module "@tanstack/react-router" {
	interface HistoryState {
		/** The person opened the card here, so the back button closes it. */
		openedHere?: boolean;
		/** The card and the list behind it are one place to scroll. */
		scrollKey?: string;
	}
}

/**
 * Which row of a page is open as a card. It stands in the address, so that the back button of the
 * browser closes the card, exactly like the X, Escape and a click beside it.
 */
export function useOpenCard(name: keyof OpenCardSearch) {
	const openId: string | null = useSearch({
		strict: false,
		select: (search: OpenCardSearch) => search[name] ?? null,
	});
	const navigate = useNavigate();
	const { history } = useRouter();

	const open = useCallback(
		(id: string) => {
			const { openedHere, scrollKey, key } = history.location.state;
			// From one card to the next is no step of its own, so closing always leads to the list.
			const isNext = new URLSearchParams(history.location.search).has(name);
			void navigate({
				to: ".",
				search: (search: OpenCardSearch) => ({ ...search, [name]: id }),
				state: {
					openedHere: !isNext || openedHere,
					scrollKey: scrollKey ?? key,
				},
				replace: isNext,
				resetScroll: false,
				// These pages ask about the card themselves, and what goes on behind it stays.
				ignoreBlocker: name === "setting" || name === "person",
			});
		},
		[navigate, history, name],
	);
	const close = useCallback(() => {
		if (history.location.state.openedHere)
			return history.back({ ignoreBlocker: true });
		void navigate({
			to: ".",
			search: (search: OpenCardSearch) => ({ ...search, [name]: undefined }),
			replace: true,
			resetScroll: false,
			ignoreBlocker: true,
		});
	}, [navigate, history, name]);

	return { openId, open, close };
}
