/**
 * Hands what the page asks about passkeys to the Runtime, and the answer back. The page can forge every
 * message here, so nothing in one proves where it comes from. The Port does.
 */

import {
	FROM_PAGE,
	type FromPage,
	type PasskeyOutcome,
	TO_PAGE,
	type ToPage,
} from "./passkey-messages";
import { connectToRuntime, PASSKEY_PORT } from "./wake";

/** Ends a question without an answer to the page. */
const waiting = new Map<string, () => void>();

async function ask({ id, question }: FromPage): Promise<void> {
	let port: chrome.runtime.Port | undefined;
	const end = () => {
		waiting.delete(id);
		port?.disconnect();
	};
	const say = (outcome: PasskeyOutcome | null) =>
		window.postMessage({ source: TO_PAGE, id, outcome } satisfies ToPage);
	const answer = (outcome: PasskeyOutcome) => {
		if (!waiting.has(id)) return;
		end();
		say(outcome);
	};
	waiting.set(id, end);
	say(null);
	// Only somebody who just did something here may be asked. The browser knows that, not the page.
	if (!navigator.userActivation.isActive) return answer({ type: "browser" });
	try {
		port = await connectToRuntime(PASSKEY_PORT);
	} catch {
		// The Extension was updated or removed. This page still has its old scripts.
		return answer({ type: "browser" });
	}
	if (!waiting.has(id)) return port.disconnect();
	port.onMessage.addListener(answer);
	port.onDisconnect.addListener(() => answer({ type: "browser" }));
	port.postMessage(question);
}

window.addEventListener(
	"message",
	({ source, data }: MessageEvent<FromPage | undefined>) => {
		if (source !== window || data?.source !== FROM_PAGE) return;
		if (typeof data.id !== "string") return;
		if (data.question === null) waiting.get(data.id)?.();
		else if (!waiting.has(data.id)) void ask(data);
	},
);

// Somebody who comes back to this page has not asked for anything.
window.addEventListener("pagehide", () => {
	for (const end of [...waiting.values()]) end();
});
