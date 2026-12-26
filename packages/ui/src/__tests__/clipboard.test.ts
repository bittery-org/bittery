import { afterEach, expect, mock, test } from "bun:test";
import { copyText, setHostClipboard } from "../lib/clipboard";

const writeInBrowser = mock(async (_text: string) => {});
Object.defineProperty(navigator, "clipboard", {
	configurable: true,
	value: { writeText: writeInBrowser },
});

afterEach(() => {
	setHostClipboard(null);
	writeInBrowser.mockClear();
});

test("a host that writes the clipboard itself learns whether it is a secret", async () => {
	const writeInHost = mock(async (_copy: object) => {});
	setHostClipboard(writeInHost);
	await copyText("hunter2", { isSecret: true });
	await copyText("lena", { isSecret: false });
	expect(writeInHost.mock.calls).toEqual([
		[{ text: "hunter2", isSecret: true }],
		[{ text: "lena", isSecret: false }],
	]);
	expect(writeInBrowser).not.toHaveBeenCalled();
});

test("only the host clears what it wrote", async () => {
	const writeInHost = mock(async (_copy: object) => {});
	setHostClipboard(writeInHost);
	const later: (() => void)[] = [];
	const setTimeoutBefore = globalThis.setTimeout;
	globalThis.setTimeout = ((run: () => void) =>
		later.push(run)) as unknown as typeof setTimeout;
	try {
		await copyText("hunter2", { isSecret: true });
		for (const run of later) run();
	} finally {
		globalThis.setTimeout = setTimeoutBefore;
	}
	expect(later.length).toBeGreaterThan(0);
	expect(writeInHost).toHaveBeenCalledTimes(1);
	expect(writeInBrowser).not.toHaveBeenCalled();
});

test("without a host the browser writes, and a refusal reaches the caller", async () => {
	await copyText("lena", { isSecret: false });
	expect(writeInBrowser.mock.calls).toEqual([["lena"]]);
	writeInBrowser.mockImplementationOnce(async () => {
		throw new Error("refused");
	});
	expect(copyText("hunter2", { isSecret: true })).rejects.toThrow("refused");
});
