/**
 * The small window of the browser tests: the Runtime client over the released transport and the question
 * about a passkey, without the other pages.
 */

import "../../src/index.css";

import {
	createRuntimeClient,
	createWebActiveAccountStorage,
} from "@bittery/client-runtime/client";
import { localeStorageKey } from "@bittery/i18n";
import { createElement } from "react";
import { createRoot } from "react-dom/client";
import { applyEarlyTheme } from "../../src/lib/theme";
import { I18nProvider } from "../../src/providers/i18n-provider";
import { PASSKEY_WINDOW_PORT } from "../../src/runtime/passkey-messages";
import {
	openQuestion,
	PasskeyQuestionPage,
} from "../../src/runtime/passkey-question";
import { connectToRuntime } from "../../src/runtime/wake";
import {
	createWindowTransport,
	WINDOW_PORT,
} from "../../src/runtime/window-port";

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

const close = () => window.close();
const question = await openQuestion(
	await connectToRuntime(PASSKEY_WINDOW_PORT),
	close,
);
const root = document.getElementById("root");
if (question !== null && root !== null) {
	Object.assign(document.body.style, { width: "388px", minHeight: "0" });
	const page = createElement(PasskeyQuestionPage, {
		client,
		question,
		onCancel: close,
	});
	createRoot(root).render(createElement(I18nProvider, null, page));
}
