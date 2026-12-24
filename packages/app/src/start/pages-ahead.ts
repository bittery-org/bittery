import { useRouter } from "@tanstack/react-router";
import { useEffect } from "react";

/**
 * Gets the pages that nobody has opened yet. In a browser they come from the Server one by one, and
 * without a connection the click on one would load everything again, with nothing there to load.
 */
export function usePagesAhead() {
	const router = useRouter();
	useEffect(() => {
		let isHere = true;
		const load = async () => {
			for (const route of Object.values(router.routesById)) {
				if (!isHere) return;
				try {
					await router.loadRouteChunk(route);
				} catch {
					// It is tried again when somebody opens the page.
				}
			}
		};
		// After the page that somebody is waiting for.
		const start = setTimeout(() => void load(), 1000);
		return () => {
			isHere = false;
			clearTimeout(start);
		};
	}, [router]);
}
