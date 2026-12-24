/**
 * The small window as it will be, with its client in reach of the browser tests.
 */

import {
	createRuntimeClient,
	createWebActiveAccountStorage,
} from "@bittery/client-runtime/client";
import { localeStorageKey } from "@bittery/i18n";
import { applyEarlyTheme } from "../../src/lib/theme";
import { PASSKEY_WINDOW_PORT } from "../../src/runtime/passkey-messages";
import { openQuestion } from "../../src/runtime/passkey-question";
import { connectToRuntime } from "../../src/runtime/wake";
import {
	createWindowTransport,
	WINDOW_PORT,
} from "../../src/runtime/window-port";
import { showWindow } from "../../src/window/window";

applyEarlyTheme();
// The same words on every computer.
localStorage.setItem(localeStorageKey, "en");

const client = createRuntimeClient({
	transport: createWindowTransport(
		() => connectToRuntime(WINDOW_PORT),
		() => location.reload(),
	),
	activeAccount: createWebActiveAccountStorage(localStorage),
});
client.session().subscribe(() => undefined);

declare global {
	interface Window {
		client: typeof client;
	}
}
window.client = client;

const port = await connectToRuntime(PASSKEY_WINDOW_PORT);
const question = await openQuestion(port, () => window.close());
const root = document.getElementById("root");
if (root !== null) showWindow(root, client, question);
