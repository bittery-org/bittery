import {
	createRuntimeClient,
	createWebActiveAccountStorage,
	type RuntimeClient,
} from "@bittery/client-runtime/client";
import { applyTheme } from "../lib/theme";
import { PASSKEY_WINDOW_PORT } from "../runtime/passkey-messages";
import { openQuestion } from "../runtime/passkey-question";
import { CLOSE_WINDOW, connectToRuntime } from "../runtime/wake";
import { createWindowTransport, WINDOW_PORT } from "../runtime/window-port";
import { goOnCopying } from "./copy";
import { openServerQuestion } from "./server-question";
import { showWindow } from "./window";

/** The window starts anew each time somebody opens it. What is open lives in the document of the Runtime. */
export function connectWindow(): RuntimeClient {
	applyTheme();
	// The desktop app may have changed it.
	window.addEventListener("storage", () => applyTheme());
	return createRuntimeClient({
		transport: createWindowTransport(
			() => connectToRuntime(WINDOW_PORT),
			() => location.reload(),
		),
		activeAccount: createWebActiveAccountStorage(localStorage),
	});
}

export async function openWindow(client: RuntimeClient): Promise<void> {
	const goesOn = goOnCopying();
	const port = await connectToRuntime(PASSKEY_WINDOW_PORT);
	const question = await openQuestion(port, () => window.close());
	const server = question ? null : await openServerQuestion();
	await goesOn;
	if (!question && !server) closeWhenDone();
	const root = document.getElementById("root");
	if (root !== null) showWindow(root, client, question, server);
}

/** Somebody only came to unlock, and goes on in the page. */
function closeWhenDone(): void {
	new BroadcastChannel(CLOSE_WINDOW).onmessage = () => {
		// The same page may also stand in a tab.
		if (chrome.extension.getViews({ type: "popup" }).includes(window))
			window.close();
	};
}
