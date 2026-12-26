/** Notices that somebody signs in or up, and shows the question about it once the page has gone on. */

import {
	type RecognizedField,
	recognizeFields,
} from "../lib/field-detection/recognize";
import { brightnessInCorner } from "../lib/ground";
import {
	fitInto,
	type OpenFrame,
	openFrame,
	placeOnTop,
	standOnTop,
} from "./frame";
import {
	HAS_PASSWORD_FIELD,
	type SentLogin,
	SHOW_QUESTION,
} from "./save-messages";
import { connectToRuntime, SAVE_PORT } from "./wake";
import { isWritten, watchWriting } from "./written";

const EDGE_PX = 14;
const WIDTH_PX = 344;
const HEIGHT_PX = 276;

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
		void tell(login).catch(() => {});
	};
	document.addEventListener("submit", send, true);
	document.addEventListener(
		"input",
		({ target, isTrusted }) => {
			if (line || !(target instanceof HTMLInputElement)) return;
			// Bittery fills in as well.
			if (looked.has(target) || !(isTrusted || isWritten(target))) return;
			looked.add(target);
			if (loginIn(partOf(target))) void openLine().catch(() => {});
		},
		true,
	);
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

/**
 * Open from the first letter on. Whoever signs in leaves the page with the same click, and it would be gone
 * before the service worker has answered.
 */
let line: Promise<chrome.runtime.Port> | undefined;
/** The fields in which somebody has written since then. */
let looked = new WeakSet<EventTarget>();

function openLine(): Promise<chrome.runtime.Port> {
	if (line) return line;
	const mine = connectToRuntime(SAVE_PORT);
	const over = () => {
		if (line === mine) hangUp();
	};
	mine.then((port) => port.onDisconnect.addListener(over), over);
	line = mine;
	return mine;
}

/** The next letter opens another one. */
function hangUp(): void {
	line = undefined;
	looked = new WeakSet();
}

async function tell(sent: SentLogin): Promise<void> {
	const port = openLine();
	// The document of the Runtime closes it after one login.
	hangUp();
	(await port).postMessage(sent);
}

const hasPasswordField = () =>
	recognizeFields(document).some(
		({ meaning: { value } }) =>
			value === "currentPassword" || value === "newPassword",
	);

/** The question that stands there, or is on its way. */
let asking: { host: HTMLElement; frame?: OpenFrame } | undefined;

/** The document of the Runtime says it again and again, for as long as nobody has answered. */
async function showQuestion(): Promise<void> {
	if (asking) {
		// The page may have opened or closed a dialog since. The question goes to where somebody can reach it.
		if (!asking.frame || asking.host.parentElement === placeOnTop()) return;
		asking.frame.close();
	}
	const brightness = brightnessInCorner(WIDTH_PX, HEIGHT_PX);
	const { host, layer } = standOnTop();
	const mine: typeof asking = { host };
	asking = mine;
	layer.style.top = `${EDGE_PX}px`;
	layer.style.right = `${EDGE_PX}px`;
	const width = fitInto(innerWidth - 2 * EDGE_PX, WIDTH_PX, "width");
	layer.style.width = `${width}px`;
	const closed = () => {
		if (asking === mine) asking = undefined;
		host.remove();
	};
	try {
		const frame: OpenFrame = await openFrame(
			{ type: "open", kind: "question" },
			layer,
			brightness,
			{
				height: (px) => {
					frame.element.style.width = `${width}px`;
					frame.element.style.height = `${fitInto(innerHeight - 2 * EDGE_PX, px, "height")}px`;
				},
				closed,
			},
		);
		mine.frame = frame;
	} catch {
		closed();
	}
}
