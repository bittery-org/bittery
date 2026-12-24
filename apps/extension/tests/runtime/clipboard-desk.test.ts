import { expect, test } from "bun:test";
import {
	type Copy,
	createClipboardDesk,
} from "../../src/runtime/clipboard-desk";

function openDesk(isAllowed = true) {
	const clipboard: string[] = [];
	const answers: unknown[] = [];
	const desk = createClipboardDesk((text) => {
		if (isAllowed) clipboard.push(text);
		return isAllowed;
	}, 20);
	let copy: (copy: Copy) => void = () => {};
	desk.serveWindow({
		onMessage: { addListener: (listener: typeof copy) => (copy = listener) },
		postMessage: (answer: unknown) => answers.push(answer),
	} as unknown as chrome.runtime.Port);
	return { clipboard, answers, copy: (it: Copy) => copy(it) };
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
