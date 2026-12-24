import "../../../../packages/client-runtime/src/testing/jsdom-preload";
import { afterEach, expect, mock, test } from "bun:test";
import type { RuntimeListItem } from "@bittery/client-runtime/presentation";
import { act, cleanup, renderHook } from "@testing-library/react";

const updateItem = mock(
	async (_input: object): Promise<object> => ({
		type: "accepted",
	}),
);
const success = mock((_message: string) => {});
const failed = mock((_message: string, _options: object) => {});
let vaults = [{ id: "vault" }];
const ui = await import("@bittery/ui");
mock.module("@bittery/ui", () => ({
	...ui,
	toast: { success, error: failed },
}));
const { useState } = await import("react");
mock.module("@bittery/client-runtime/react", () => ({
	useAccountPresentationState: () => useState(null),
	useRuntimeItemsView: () => ({ vaults }),
}));
mock.module("@/hooks/use-runtime-item-mutations", () => ({
	useUpdateItem: () => ({ mutateAsync: updateItem, isPending: false }),
}));
mock.module("@/providers/i18n-provider", () => ({
	useI18n: () => ({
		m: new Proxy({}, { get: (_target, key) => () => String(key) }),
	}),
}));
const { useItemEditor } = await import("./use-item-editor");

afterEach(() => {
	cleanup();
	vaults = [{ id: "vault" }];
	for (const spy of [updateItem, success, failed]) spy.mockClear();
});

const shown = {
	id: "item",
	vaultId: "vault",
	projection: { itemId: "item", editGuard: { contentId: "as it was" } },
} as unknown as RuntimeListItem;
const typed = { title: "Typed" } as never;

function openedForm() {
	const form = renderHook(() => useItemEditor("account"));
	act(() => form.result.current.open(shown));
	return form;
}

test("a form sends what the Item was when it opened", async () => {
	const form = openedForm();
	form.rerender();
	await act(() => form.result.current.submit(typed));
	expect(updateItem.mock.calls).toEqual([
		[{ item: shown.projection, data: typed }],
	]);
	expect(success).toHaveBeenCalledWith("vaults_detail_toast_item_updated");
	expect(form.result.current.item).toBeNull();
});

test("a form says when the edit was kept and not saved", async () => {
	updateItem.mockImplementationOnce(async () => ({
		type: "itemEditNotSaved",
		operationId: "edit",
		rejectionCode: "item_version_conflict",
	}));
	const form = openedForm();
	await act(() => form.result.current.submit(typed));
	expect(success).not.toHaveBeenCalled();
	expect(failed.mock.calls[0]?.[1]).toEqual({
		description: "The item was changed somewhere else in the meantime.",
	});
	expect(form.result.current.item).toBeNull();
});

test("a form stays open when the edit fails, and closes with its Vault", async () => {
	updateItem.mockImplementationOnce(async () => {
		throw new Error("full");
	});
	const form = openedForm();
	await act(async () => {
		await expect(form.result.current.submit(typed)).rejects.toThrow("full");
	});
	expect(form.result.current.item).toBe(shown);
	vaults = [];
	form.rerender();
	expect(form.result.current.item).toBeNull();
});
