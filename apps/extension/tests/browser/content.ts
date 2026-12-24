/** Does what a website can do that has taken over the process of its content script. */

import { WAKE } from "../../src/runtime/wake";
import { WINDOW_PORT } from "../../src/runtime/window-port";

async function attack(name: string) {
	await chrome.runtime.sendMessage(WAKE);
	const answers: unknown[] = [];
	const port = chrome.runtime.connect({ name });
	const closed = new Promise<boolean>((resolve) => {
		port.onDisconnect.addListener(() => resolve(true));
		setTimeout(() => resolve(false), 1_000);
	});
	port.onMessage.addListener((answer) => answers.push(answer));
	port.postMessage({
		type: "observe",
		id: "1",
		json: JSON.stringify({ type: "runtimeStatus", accountId: null }),
	});
	return { closed: await closed, answers };
}

if (location.pathname === "/attack") {
	const asWindow = await attack(WINDOW_PORT);
	const asNobody = await attack("anything");
	document.documentElement.dataset.result = JSON.stringify({
		asWindow,
		asNobody,
		canReadStorage: "storage" in chrome,
		databases: (await indexedDB.databases()).length,
	});
}
