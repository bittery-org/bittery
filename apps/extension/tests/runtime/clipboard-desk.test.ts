import { expect, test } from "bun:test";
import type { RuntimeClient } from "@bittery/client-runtime/client";
import {
	type Copy,
	createClipboardDesk,
	type FromCopyWindow,
} from "../../src/runtime/clipboard-desk";

function openDesk(isAllowed = true) {
	const clipboard: string[] = [];
	const answers: unknown[] = [];
	let access = "unlocked";
	let changed = () => {};
	const session = {
		getSnapshot: () => ({ accounts: [{ accountId: "a", access }] }),
		subscribe: (listener: () => void) => (changed = listener),
	};
	const desk = createClipboardDesk(
		{ session: () => session } as unknown as RuntimeClient,
		(text) => {
			if (isAllowed) clipboard.push(text);
			return isAllowed;
		},
		20,
	);
	let say: (message: FromCopyWindow) => void = () => {};
	desk.serveWindow({
		onMessage: { addListener: (listener: typeof say) => (say = listener) },
		postMessage: (answer: unknown) => answers.push(answer),
	} as unknown as chrome.runtime.Port);
	return {
		clipboard,
		answers,
		say: (message: FromCopyWindow) => say(message),
		copy: (it: Copy) => say({ type: "copy", ...it }),
		lock: () => {
			access = "locked";
			changed();
			access = "unlocked";
		},
	};
}

const later = () => Bun.sleep(40);

test("a secret leaves the clipboard, and anything else stays", async () => {
	const { clipboard, answers, copy } = openDesk();
	copy({ text: "first", isSecret: true });
	expect(clipboard).toEqual(["first"]);
	await later();
	expect(clipboard).toEqual(["first", ""]);
	copy({ text: "mira", isSecret: false });
	await later();
	expect(clipboard).toEqual(["first", "", "mira"]);
	expect(answers).toEqual(["copied", "copied"]);
});

test("what was copied last decides when it is cleared", async () => {
	const { clipboard, copy } = openDesk();
	copy({ text: "first", isSecret: true });
	copy({ text: "mira", isSecret: false });
	await later();
	expect(clipboard).toEqual(["first", "mira"]);
});

test("the window hears when the browser refuses", () => {
	const { answers, copy } = openDesk(false);
	copy({ text: "first", isSecret: true });
	expect(answers).toEqual(["refused"]);
});

test("the window goes on where somebody copied, for a while and not after a lock", async () => {
	const { answers, say, lock } = openDesk();
	const last = { accountId: "a", itemId: "bank", next: "password" } as const;
	const goesOn = () => {
		say({ type: "goOn" });
		return answers.at(-1);
	};
	expect(goesOn()).toEqual({ last: null });
	say({ type: "copied", last });
	expect(goesOn()).toEqual({ last });
	lock();
	expect(goesOn()).toEqual({ last: null });
	say({ type: "copied", last });
	await later();
	expect(goesOn()).toEqual({ last: null });
});
