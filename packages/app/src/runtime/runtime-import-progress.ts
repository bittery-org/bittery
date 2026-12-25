import {
	type RuntimeClient,
	RuntimeRequestError,
} from "@bittery/client-runtime/client";

import type { OperationsProjection } from "@bittery/client-runtime/protocol";

/** Looks at the Operations until `find` finds in them what it wants to know. */
export function waitForOperations<Answer>(
	client: Pick<RuntimeClient, "operations">,
	accountId: string,
	signal: AbortSignal,
	find: (projection: OperationsProjection) => Answer | undefined,
) {
	const store = client.operations(accountId);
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
			reject(new DOMException("Import presentation detached", "AbortError"));
		};
		const read = () => {
			if (settled) return;
			const snapshot = store.getSnapshot();
			if (snapshot.state === "failed") {
				cleanup();
				reject(
					new RuntimeRequestError(
						snapshot.code,
						"Operation observation failed",
					),
				);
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
