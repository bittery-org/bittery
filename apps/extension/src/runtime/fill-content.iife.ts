import {
	type Field,
	fillFields,
	pageFields,
	rememberFields,
} from "./fill-content";

import { noticeLogins } from "./save-content";

rememberFields();
noticeLogins();
let waiting: { nonce: string; fields: Field[] } | undefined;
window.addEventListener("pagehide", () => {
	waiting = undefined;
});
chrome.runtime.onMessage.addListener((message, sender, answer) => {
	if (
		sender.id !== chrome.runtime.id ||
		sender.tab ||
		message.url !== location.href ||
		document.visibilityState !== "visible"
	)
		return;
	const fields = pageFields(document).filter((field) => field.kind === "login");
	if (message.type === "fields") {
		waiting = { fields, nonce: message.nonce };
		answer(fields.map((field) => field.value));
	} else if (message.type === "fill") {
		const before = waiting;
		waiting = undefined;
		const unchanged =
			before?.nonce === message.nonce &&
			before?.fields.length === fields.length &&
			fields.every(
				({ input, value }, index) =>
					before.fields[index]?.input === input &&
					before.fields[index]?.value === value,
			);
		answer(unchanged && fillFields(fields, message.values));
	}
});
