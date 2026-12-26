/** Does what a website can do that has taken over the process of its content script. */

import {
	FILL_PORT,
	LIST_PORT,
	PASSKEY_PORT,
	WAKE,
} from "../../src/runtime/wake";
import { WINDOW_PORT } from "../../src/runtime/window-port";

const OBSERVE = {
	type: "observe",
	id: "1",
	json: JSON.stringify({ type: "runtimeStatus", accountId: null }),
};

async function attack(name: string, message: object = OBSERVE) {
	await chrome.runtime.sendMessage(WAKE);
	const answers: unknown[] = [];
	const port = chrome.runtime.connect({ name });
	const closed = new Promise<boolean>((resolve) => {
		port.onDisconnect.addListener(() => resolve(true));
		setTimeout(() => resolve(false), 1_000);
	});
	port.onMessage.addListener((answer) => answers.push(answer));
	port.postMessage(message);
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

/** Asks for what belongs to another website, and says that it is that one. */
if (location.pathname === "/claim") {
	const origin = "https://leine-bank.example";
	const claim = { origin, address: origin, sender: { origin } };
	document.documentElement.dataset.result = JSON.stringify({
		list: await attack(LIST_PORT, { type: "open", kind: "login", ...claim }),
		fill: await attack(FILL_PORT, {
			type: "wanted",
			values: ["userName", "password"],
			...claim,
		}),
		passkey: await attack(PASSKEY_PORT, {
			kind: "use",
			challenge: "Y2hhbGxlbmdl",
			rpId: "localhost",
			mustVerify: false,
			allowed: [],
			...claim,
			origin: "http://localhost",
		}),
	});
}
