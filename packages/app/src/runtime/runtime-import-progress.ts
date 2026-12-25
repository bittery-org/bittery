import {
	RuntimeRequestError,
	type RuntimeStore,
} from "@bittery/client-runtime/client";

/** Looks at what Core shows until `find` finds in it what it wants to know. */
export function waitFor<Shown, Answer>(
	store: RuntimeStore<Shown>,
	signal: AbortSignal,
	find: (shown: Shown) => Answer | undefined,
) {
	return new Promise<Answer>((resolve, reject) => {
		let unsubscribe = () => {};
		let settled = false;
		const cleanup = () => {
			settled = true;
			unsubscribe();
			signal.removeEventListener("abort", abort);
		};
		const abort = () => {
			cleanup();
			reject(new DOMException("Nobody waits any more", "AbortError"));
		};
		const read = () => {
			if (settled) return;
			const snapshot = store.getSnapshot();
			if (snapshot.state === "failed") {
				cleanup();
				reject(new RuntimeRequestError(snapshot.code, "Observation failed"));
				return;
			}
			if (snapshot.state !== "ready") return;
			try {
				const answer = find(snapshot.value);
				if (answer === undefined) return;
				cleanup();
				resolve(answer);
			} catch (error) {
				cleanup();
				reject(error);
			}
		};
		if (signal.aborted) {
			abort();
			return;
		}
		signal.addEventListener("abort", abort, { once: true });
		unsubscribe = store.subscribe(read);
		if (settled) unsubscribe();
		else read();
	});
}
