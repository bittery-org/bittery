import { useNavigate, useRouter, useSearch } from "@tanstack/react-router";
import { useCallback } from "react";

/** What the address says about the page. The id tells nothing about what the Item is. */
export interface OpenItemSearch {
	itemId?: string;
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
 * Which Item is open. It stands in the address, so that the back button of the browser closes the
 * card, exactly like the X, Escape and a click beside it.
 */
export function useOpenItem() {
	const openId: string | null = useSearch({
		strict: false,
		select: ({ itemId }: OpenItemSearch) => itemId ?? null,
	});
	const navigate = useNavigate();
	const { history } = useRouter();

	const open = useCallback(
		(itemId: string) => {
			const { openedHere, scrollKey, key } = history.location.state;
			// From one card to the next is no step of its own, so closing always leads to the list.
			const isNext = new URLSearchParams(history.location.search).has("itemId");
			void navigate({
				to: ".",
				search: (search: OpenItemSearch) => ({ ...search, itemId }),
				state: {
					openedHere: !isNext || openedHere,
					scrollKey: scrollKey ?? key,
				},
				replace: isNext,
				resetScroll: false,
			});
		},
		[navigate, history],
	);
	const close = useCallback(() => {
		if (history.location.state.openedHere)
			return history.back({ ignoreBlocker: true });
		void navigate({
			to: ".",
			search: (search: OpenItemSearch) => ({ ...search, itemId: undefined }),
			replace: true,
			resetScroll: false,
			ignoreBlocker: true,
		});
	}, [navigate, history]);

	return { openId, open, close };
}
