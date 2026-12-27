/** Notices that somebody signs in or up, and shows the question about it once the page has gone on. */

import {
	type RecognizedField,
	recognizeFields,
} from "../lib/field-detection/recognize";
import { isWritten, watchWriting } from "./written";

interface SentLogin {
	userName: string;
	password: string;
}

export function noticeLogins(): void {
	watchWriting();
	/** Somebody has clicked or pressed Enter, and nothing was sent for that yet. */
	let hasActed = false;
	let isEnterDown = false;
	const send = ({ target, isTrusted }: Event) => {
		// A page can send its form itself, and the event looks the same. One click is one sign-in.
		if (!isTrusted || !hasActed || !navigator.userActivation.isActive) return;
		const { login, field } = loginIn(partOf(target)) ?? {};
		if (!login || (field && !isWritten(field))) return;
		hasActed = false;
		if (login.password)
			void chrome.runtime
				.sendMessage({ type: "submitted", ...login })
				.catch(() => {});
	};
	document.addEventListener("submit", send, true);
	// Many pages send without a form.
	document.addEventListener(
		"keydown",
		(event) => {
			if (event.key !== "Enter" || !event.isTrusted || event.repeat) return;
			hasActed = true;
			isEnterDown = true;
			if (event.target instanceof HTMLInputElement) send(event);
		},
		true,
	);
	document.addEventListener("keyup", () => (isEnterDown = false), true);
	document.addEventListener(
		"click",
		(event) => {
			const { target, isTrusted } = event;
			// With Enter the browser clicks the button of the form as well.
			if (isTrusted && !isEnterDown) hasActed = true;
			const isButton =
				target instanceof Element &&
				target.closest("button, [role=button], input[type=submit]") !== null;
			if (isButton) send(event);
		},
		true,
	);
}

function partOf(target: EventTarget | null): RecognizedField[] {
	if (!(target instanceof Element)) return [];
	const fields = recognizeFields(document, target);
	const { part } = fields.find(({ part }) => part.contains(target)) ?? {};
	return fields.filter((it) => it.part === part);
}

/** What stands there, if somebody signs in or up with it, and the field with the password. */
function loginIn(
	fields: readonly RecognizedField[],
): { login: SentLogin; field?: RecognizedField["input"] } | undefined {
	const filled = (...wanted: string[]) =>
		wanted
			.map(
				(value) =>
					fields.find(
						({ input, meaning }) => meaning.value === value && input.value,
					)?.input,
			)
			.find(Boolean);
	// After a change the new one is what counts.
	const field = filled("newPassword", "currentPassword");
	const password = field?.value ?? "";
	const isLogin = fields.some(
		({ meaning: { purpose, value } }) =>
			value === "username" || purpose === "signUp" || purpose === "signIn",
	);
	if (password === "" && !isLogin) return undefined;
	const [first] = fields;
	const repeated =
		first?.part.querySelector<HTMLInputElement>(
			"input[autocomplete~=username i]",
		)?.value ?? "";
	// On its own page for the password a website repeats the name where only we see it.
	const userName =
		filled("username", "email")?.value || (password ? repeated : "");
	return userName || password
		? { login: { userName, password }, field }
		: undefined;
}
