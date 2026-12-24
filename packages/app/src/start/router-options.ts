import type { ParsedLocation } from "@tanstack/react-router";
import { WaitingPage } from "../outside/outside-page";

/** How the pages follow each other, the same in every app that shows them. */
export const routerOptions = {
	scrollRestoration: true,
	// A list and the card that opens in it are one place, so neither moves the other.
	getScrollRestorationKey: ({ state }: ParsedLocation) =>
		state.scrollKey ?? state.key ?? "",
	defaultPreloadStaleTime: 0,
	defaultPendingMinMs: 350,
	defaultPendingComponent: WaitingPage,
};
