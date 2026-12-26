/** The small window, with its client in reach of the browser tests. */

import { localeStorageKey } from "@bittery/i18n";
import { connectWindow, openWindow } from "../../src/window/open";

// The same words on every computer.
localStorage.setItem(localeStorageKey, "en");

const client = connectWindow();
client.session().subscribe(() => undefined);

declare global {
	interface Window {
		client: typeof client;
	}
}
window.client = client;

await openWindow(client);
