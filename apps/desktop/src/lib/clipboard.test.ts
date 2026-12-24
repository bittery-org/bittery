import { expect, test } from "bun:test";
import { copyThroughTauri } from "./clipboard";

test("a copy of the shared pages is a secret, and only the Tauri process clears it", async () => {
	const clipboard = { writeText: async (_text: string) => {} };
	const copied: unknown[] = [];
	copyThroughTauri(clipboard, async (args) => {
		copied.push(args);
	});

	await clipboard.writeText("correct horse");
	await clipboard.writeText("");
	expect(copied).toEqual([{ text: "correct horse", isSecret: true }]);
});
