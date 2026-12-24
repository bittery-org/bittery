/** The small window of the browser tests: the Runtime client over the released transport, without pages. */

import {
	createRuntimeClient,
	createWebActiveAccountStorage,
} from "@bittery/client-runtime/client";
import { connectToRuntime } from "../../src/runtime/wake";
import {
	createWindowTransport,
	WINDOW_PORT,
} from "../../src/runtime/window-port";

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
