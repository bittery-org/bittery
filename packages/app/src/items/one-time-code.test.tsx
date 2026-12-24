import { afterEach, expect, mock, test } from "bun:test";
import { act, cleanup, renderHook } from "@testing-library/react";
import type { Item } from "./items-provider";

const itemTotp = mock(
	async ({ itemId }: { accountId: string; itemId: string }) =>
		itemId === "broken" ? Promise.reject(new Error("no code")) : "123456",
);
const itemTotpKey = mock(async () => "JBSW");
const client = { itemTotp, itemTotpKey };
mock.module("@bittery/client-runtime/react", () => ({
	useRuntimeClient: () => client,
}));
const { useOneTimeCode, useWithCodeKey } = await import("./one-time-code");

const now = Date.now;
afterEach(() => {
	cleanup();
	itemTotp.mockClear();
	Date.now = now;
});

const item = (id: string, updatedAt = "1") =>
	({ id, accountId: "account", projection: { updatedAt } }) as Item;
const settle = () => act(() => Bun.sleep(0));

test("a code comes from Core in two halves, once for each turn and at once for a new key", async () => {
	Date.now = () => 1_000_000_000;
	const { result, rerender } = renderHook(
		(shown: Item) => useOneTimeCode(shown),
		{
			initialProps: item("mail"),
		},
	);
	await settle();
	expect(result.current).toEqual(["123", "456"]);
	rerender(item("mail"));
	await settle();
	expect(itemTotp.mock.calls).toEqual([
		[{ accountId: "account", itemId: "mail" }],
	]);

	rerender(item("mail", "2"));
	await settle();
	expect(itemTotp).toHaveBeenCalledTimes(2);
	Date.now = () => 1_000_030_000;
	rerender(item("mail", "2"));
	await settle();
	expect(itemTotp).toHaveBeenCalledTimes(3);
});

test("an Item whose key is damaged shows no code", async () => {
	const { result } = renderHook(() => useOneTimeCode(item("broken")));
	await settle();
	expect(result.current).toBeNull();
});

test("the key is asked for only where somebody needs it, and only for an Item with codes", async () => {
	const without = renderHook(() => useWithCodeKey(item("mail")));
	expect(without.result.current?.id).toBe("mail");
	expect(itemTotpKey).not.toHaveBeenCalled();

	const withCode = { ...item("mail"), hasTotp: true };
	const { result } = renderHook(() => useWithCodeKey(withCode));
	expect(result.current).toBeNull();
	await settle();
	expect(result.current?.totpSecret).toBe("JBSW");
});
