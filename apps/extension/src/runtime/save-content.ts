/** Notices that somebody signs in or up, and shows the question about it once the page has gone on. */

import {
	type RecognizedField,
	recognizeFields,
} from "../lib/field-detection/recognize";
import { fitInto, type OpenFrame, openFrame, standOnTop } from "./frame";
import {
	HAS_PASSWORD_FIELD,
	type SentLogin,
	SHOW_QUESTION,
} from "./save-messages";
import { connectToRuntime, SAVE_PORT } from "./wake";

const EDGE_PX = 14;
const WIDTH_PX = 344;

export function noticeLogins(): void {
	const send = ({ target, isTrusted }: Event) => {
		// What a page sends by itself nobody has typed.
		if (!isTrusted || !navigator.userActivation.isActive) return;
		const login = loginIn(partOf(target));
		if (login) void tell(login).catch(() => {});
	};
	document.addEventListener("submit", send, true);
	// Many pages send without a form.
	document.addEventListener(
		"keydown",
		(event) => {
			if (event.key === "Enter" && event.target instanceof HTMLInputElement)
				send(event);
		},
		true,
	);
	document.addEventListener(
		"click",
		(event) => {
			const { target } = event;
			const isButton =
				target instanceof Element &&
				target.closest("button, [role=button], input[type=submit]") !== null;
			if (isButton) send(event);
		},
		true,
	);
	chrome.runtime.onMessage.addListener((message, _sender, answer) => {
		if (message === HAS_PASSWORD_FIELD) answer(hasPasswordField());
		if (message === SHOW_QUESTION) void showQuestion();
	});
}

function partOf(target: EventTarget | null): RecognizedField[] {
	if (!(target instanceof Element)) return [];
	const fields = recognizeFields(document, target);
	const { part } = fields.find(({ part }) => part.contains(target)) ?? {};
	return fields.filter((it) => it.part === part);
}

/** What was typed there, if somebody signs in or up with it. */
export function loginIn(
	fields: readonly RecognizedField[],
): SentLogin | undefined {
	const typed = (...wanted: string[]) =>
		wanted
			.map(
				(value) =>
					fields.find(
						({ input, meaning }) => meaning.value === value && input.value,
					)?.input.value,
			)
			.find(Boolean) ?? "";
	// After a change the new one is what counts.
	const password = typed("newPassword", "currentPassword");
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
	const userName = typed("username", "email") || (password ? repeated : "");
	return userName || password ? { userName, password } : undefined;
}

/** A click and what it sends are one sign-in. */
const SAME_FOR_MS = 1_000;
let told: string | undefined;

async function tell(sent: SentLogin): Promise<void> {
	const login = JSON.stringify(sent);
	if (told === login) return;
	told = login;
	setTimeout(() => {
		if (told === login) told = undefined;
	}, SAME_FOR_MS);
	(await connectToRuntime(SAVE_PORT)).postMessage(sent);
}

const hasPasswordField = () =>
	recognizeFields(document).some(
		({ meaning: { value } }) =>
			value === "currentPassword" || value === "newPassword",
	);

let isAsking = false;

async function showQuestion(): Promise<void> {
	if (isAsking) return;
	isAsking = true;
	const { host, root } = standOnTop();
	host.style.top = `${EDGE_PX}px`;
	host.style.right = `${EDGE_PX}px`;
	const width = fitInto(innerWidth - 2 * EDGE_PX, WIDTH_PX, "width");
	host.style.width = `${width}px`;
	const closed = () => {
		isAsking = false;
		host.remove();
	};
	try {
		const frame: OpenFrame = await openFrame(
			{ type: "open", kind: "question" },
			root,
			{
				height: (px) => {
					frame.element.style.width = `${width}px`;
					frame.element.style.height = `${fitInto(innerHeight - 2 * EDGE_PX, px, "height")}px`;
				},
				closed,
			},
		);
	} catch {
		closed();
	}
}
