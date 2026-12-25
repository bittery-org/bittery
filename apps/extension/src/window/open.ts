import {
	createRuntimeClient,
	createWebActiveAccountStorage,
	type RuntimeClient,
} from "@bittery/client-runtime/client";
import { applyTheme } from "../lib/theme";
import { PASSKEY_WINDOW_PORT } from "../runtime/passkey-messages";
import { openQuestion } from "../runtime/passkey-question";
import { connectToRuntime } from "../runtime/wake";
import { createWindowTransport, WINDOW_PORT } from "../runtime/window-port";
import { openServerQuestion } from "./server-question";
import { showWindow } from "./window";

/** The window starts anew each time somebody opens it. What is open lives in the document of the Runtime. */
export function connectWindow(): RuntimeClient {
	applyTheme();
	// The desktop app may have changed it.
	window.addEventListener("storage", applyTheme);
	return createRuntimeClient({
		transport: createWindowTransport(
			() => connectToRuntime(WINDOW_PORT),
			() => location.reload(),
		),
		activeAccount: createWebActiveAccountStorage(localStorage),
	});
}

export async function openWindow(client: RuntimeClient): Promise<void> {
	const port = await connectToRuntime(PASSKEY_WINDOW_PORT);
	const question = await openQuestion(port, () => window.close());
	const server = question ? null : await openServerQuestion();
	const root = document.getElementById("root");
	if (root !== null) showWindow(root, client, question, server);
}
