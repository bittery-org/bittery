import type { RuntimeClient } from "@bittery/client-runtime/client";

type Client = Pick<
	RuntimeClient,
	"session" | "recheckDevice" | "networkReturned" | "recordActivity"
>;

/** Core needs no more than this to tell use from no use. The shortest time is one minute. */
const ACTIVITY_EVERY_MS = 5_000;
const RETRY_MS = 1_000;

/**
 * Lets Core decide again whenever this page may be out of date: another tab stored something, or
 * the page comes back after it was hidden, frozen or asleep. Core reads the clock and the stored
 * data, so it does not matter which messages got lost.
 */
export function keepTabCurrent(
	client: Client,
	onChangeInAnotherTab: (listener: () => void) => void,
	restart: () => void = () => window.location.reload(),
): void {
	let running: Promise<void> | undefined;
	let again = false;
	let retry: ReturnType<typeof setTimeout> | undefined;
	const recheck = (): Promise<void> => {
		again = true;
		running ??= (async () => {
			while (again) {
				again = false;
				const { restartRequired, behind } = await client.recheckDevice();
				if (restartRequired) restart();
				else if (behind) {
					clearTimeout(retry);
					retry = setTimeout(recheckSoon, RETRY_MS);
				}
			}
		})().finally(() => {
			running = undefined;
		});
		return running;
	};
	// The next change or the next return asks again, so a failure needs no answer here.
	const recheckSoon = () => void recheck().catch(() => {});
	onChangeInAnotherTab(recheckSoon);

	window.addEventListener("online", () => {
		void client.networkReturned().catch(() => {});
	});

	const isUnlocked = () => client.session().getSnapshot().state === "unlocked";
	document.addEventListener("visibilitychange", () => {
		// Opacity keeps the focus, which `visibility` would take away.
		const { style } = document.body;
		if (document.visibilityState === "hidden") {
			if (isUnlocked()) style.opacity = "0";
			return;
		}
		if (style.opacity === "") return recheckSoon();
		// Without an answer nothing may be shown. A new document starts locked.
		void recheck().then(() => {
			style.opacity = "";
		}, restart);
	});
}

/** Tells Core that somebody uses this page. Only real input counts. */
export function reportActivity(client: Client): void {
	let reportedAt = 0;
	const report = () => {
		const { state, accountId } = client.session().getSnapshot();
		const now = Date.now();
		if (
			state !== "unlocked" ||
			accountId === null ||
			Math.abs(now - reportedAt) < ACTIVITY_EVERY_MS
		)
			return;
		reportedAt = now;
		void client.recordActivity(accountId).catch(() => {});
	};
	for (const type of ["pointerdown", "pointermove", "keydown", "wheel"])
		window.addEventListener(type, report, { capture: true, passive: true });
}
