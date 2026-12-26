import { afterEach, expect, mock, test } from "bun:test";
import { act, cleanup } from "@testing-library/react";
import { login, openAccounts, vault } from "../testing/open-account";

interface Said {
	text: string;
	undo?: () => void;
}
const said: Said[] = [];
const say = (text: string, options?: { action?: { onClick: () => void } }) => {
	said.push({ text, undo: options?.action?.onClick });
};
mock.module("../frame/messages", () => ({
	useToast: () => Object.assign(say, { error: say }),
}));
const { useTrash } = await import("./use-trash");
const { ItemsProvider, useItems } = await import("./items-provider");

afterEach(() => {
	cleanup();
	said.length = 0;
});

let moves: ReturnType<typeof useTrash>;
let bakery: ReturnType<typeof useItems>["items"][number] | undefined;
function Page() {
	moves = useTrash();
	bakery = useItems().items[0];
	return null;
}

async function open() {
	const account = await openAccounts("mine");
	await account.show([vault("Home")], [login("Bakery", "Home")]);
	account.render(
		<ItemsProvider>
			<Page />
		</ItemsProvider>,
	);
	if (!bakery) throw new Error("The Item is not there.");
	return { ...account, bakery };
}

test("each way offers the other one, and the way back ends there", async () => {
	for (const [way, back, words] of [
		["trash", "restoreItem", "Bakery is in the Trash"],
		["restore", "trashItem", "Bakery is back in Home"],
	] as const) {
		const { bakery, answer, sent, settled, runtime } = await open();
		const accepted = () =>
			answer({ type: "succeeded", value: { type: "accepted" } as never });
		const isDone = moves[way](bakery);
		await settled();
		// Nothing is said before it is so.
		expect(said).toEqual([]);
		await accepted();
		expect(await isDone).toBe(true);
		expect(said.map(({ text }) => text)).toEqual([words]);

		act(() => said[0]?.undo?.());
		await settled();
		expect(sent(back)).toMatchObject([
			{ accountId: "mine", itemId: bakery.id },
		]);
		await accepted();
		expect(said).toHaveLength(1);
		said.length = 0;
		cleanup();
		await runtime.close();
	}
});

test("what did not work is not said to be in the Trash", async () => {
	const { bakery, answer, settled, runtime } = await open();
	const isDone = moves.trash(bakery);
	await settled();
	await answer({
		type: "failed",
		value: { code: "ACCESS_DENIED", message: "no" },
	});
	expect(await isDone).toBe(false);
	expect(said).toHaveLength(1);
	expect(said[0]?.text).not.toContain("Trash");
	expect(said[0]?.undo).toBeUndefined();
	await runtime.close();
});
