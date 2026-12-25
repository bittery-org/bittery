import { afterEach, expect, mock, test } from "bun:test";
import type { RuntimeListItem } from "@bittery/client-runtime/presentation";
import { act, cleanup, renderHook } from "@testing-library/react";
import type { ItemChange } from "./entry/use-entry-form";

const updateItem = mock(
	async (_input: object): Promise<object> => ({
		type: "accepted",
	}),
);
const checkItem = mock(async (_input: object) => {});
const success = mock((_message: string) => {});
const failed = mock((_message: string, _options: object) => {});
let vaults = [{ id: "vault" }];
let isOn = false;
const ui = await import("@bittery/ui");
mock.module("@bittery/ui", () => ({
	...ui,
	toast: Object.assign(success, { success, error: failed }),
}));
const { useRef, useState } = await import("react");
const { toast } = await import("@bittery/ui");
mock.module("../frame/messages", () => ({ useToast: () => toast }));
mock.module("@bittery/client-runtime/react", () => ({
	useAccountPresentationState: () => {
		const [value, setValue] = useState<unknown>(null);
		const current = useRef<unknown>(null);
		const set = (next: unknown) => {
			current.current = next;
			setValue(next);
		};
		return [value, set, () => current.current];
	},
	useRuntimeItemsView: () => ({ accountId: "account", vaults }),
	useRuntimeTravelMode: () => ({ state: "ready", value: { isOn } }),
}));
mock.module("../runtime/use-runtime-item-mutations", () => ({
	useUpdateItem: () => ({ mutateAsync: updateItem, isPending: false }),
	useCheckItem: () => ({ mutateAsync: checkItem }),
}));
const upload = mock(async ({ name }: { name: string }) => ({
	attachmentId: name,
}));
const rename = mock(async (_input: object) => {});
const remove = mock(async (_id: string) => {});
mock.module("../runtime/use-runtime-item-attachments", () => ({
	useRuntimeItemAttachments: () => ({
		upload: { mutateAsync: upload },
		rename: { mutateAsync: rename },
		remove: { mutateAsync: remove },
	}),
}));
mock.module("@bittery/i18n/react", () => ({
	useI18n: () => ({
		m: new Proxy({}, { get: (_target, key) => () => String(key) }),
	}),
}));
const { useItemEditor } = await import("./use-item-editor");

afterEach(() => {
	cleanup();
	vaults = [{ id: "vault" }];
	isOn = false;
	for (const spy of [
		updateItem,
		checkItem,
		success,
		failed,
		upload,
		rename,
		remove,
		stored,
		removed,
	])
		spy.mockClear();
});

const shown = {
	id: "item",
	vaultId: "vault",
	projection: { itemId: "item", editGuard: { contentId: "as it was" } },
} as unknown as RuntimeListItem;
const files = { added: [], renamed: [], removed: [] };
const typed: ItemChange = {
	data: { title: "Typed" },
	removedPasskeys: [],
	files,
	vaultId: "vault",
};
const stored = mock((_id: string, _storedId: string) => {});
const removed = mock((_id: string) => {});
const done = { stored, removed };

function openedForm() {
	const form = renderHook(() => useItemEditor("account"));
	act(() => form.result.current.open(shown));
	return form;
}

test("a form sends what the Item was when it opened", async () => {
	const form = openedForm();
	form.rerender();
	await act(() => form.result.current.submit(typed, done));
	expect(updateItem.mock.calls).toEqual([
		[{ item: shown.projection, data: typed.data, removedPasskeys: [] }],
	]);
	expect(success).toHaveBeenCalledWith("item_changes_saved");
	expect(form.result.current.item).toBeNull();
});

test("an answer that comes late does not close the form that somebody opened since", async () => {
	let accept = (_answer: object) => {};
	updateItem.mockImplementationOnce(
		() =>
			new Promise((resolve) => {
				accept = resolve;
			}),
	);
	const form = openedForm();
	const saving = form.result.current.submit(typed, done);
	const other = { ...shown, id: "other" };
	act(() => form.result.current.open(other));
	await act(async () => {
		accept({ type: "accepted" });
		await saving;
	});
	expect(form.result.current.item).toBe(other);
});

test("saved is not said before the Item has reached its other Vault", async () => {
	const form = openedForm();
	await act(async () => {
		await form.result.current.submit({ ...typed, vaultId: "other" }, done);
	});
	expect(updateItem).toHaveBeenCalled();
	expect(success).not.toHaveBeenCalled();
});

test("a form says when the edit was kept and not saved", async () => {
	updateItem.mockImplementationOnce(async () => ({
		type: "itemEditNotSaved",
		operationId: "edit",
		rejectionCode: "item_version_conflict",
	}));
	const form = openedForm();
	await act(() => form.result.current.submit(typed, done));
	expect(success).not.toHaveBeenCalled();
	expect(failed.mock.calls[0]?.[1]).toEqual({
		description: "The item was changed somewhere else in the meantime.",
	});
	expect(form.result.current.item).toBeNull();
});

test("a form stays open when the edit fails or its Vault is gone, and a journey closes it", async () => {
	updateItem.mockImplementationOnce(async () => {
		throw new Error("full");
	});
	const form = openedForm();
	await act(async () => {
		await expect(form.result.current.submit(typed, done)).rejects.toThrow(
			"full",
		);
	});
	expect(form.result.current.item).toBe(shown);
	vaults = [];
	form.rerender();
	expect(form.result.current.item).toBe(shown);
	isOn = true;
	form.rerender();
	expect(form.result.current.item).toBeNull();
});

test("a file that the Server refuses keeps the form open, and nothing else happens", async () => {
	upload.mockImplementationOnce(async () => ({ attachmentId: "stored-a" }));
	upload.mockImplementationOnce(async () => {
		throw new Error("too large");
	});
	const form = openedForm();
	const added = ["a", "b"].map((id) => ({
		id,
		name: `${id}.txt`,
		file: new File(["x"], id),
	}));
	await act(async () => {
		await expect(
			form.result.current.submit(
				{ ...typed, files: { ...files, added, removed: ["old"] } },
				done,
			),
		).rejects.toThrow("too large");
	});
	// The form knows which file is there already, so the next try does not send it twice.
	expect(stored.mock.calls).toEqual([["a", "stored-a"]]);
	expect(updateItem).not.toHaveBeenCalled();
	expect(remove).not.toHaveBeenCalled();
	expect(form.result.current.item).toBe(shown);
});

test("files change before the Item, because Core changes none while an edit waits to be sent", async () => {
	const order: string[] = [];
	upload.mockImplementationOnce(async () => {
		order.push("upload");
		return { attachmentId: "stored-a" };
	});
	rename.mockImplementationOnce(async () => void order.push("rename"));
	remove.mockImplementationOnce(async () => void order.push("remove"));
	updateItem.mockImplementationOnce(async () => {
		order.push("edit");
		return { type: "accepted" };
	});
	const form = openedForm();
	const changes = {
		added: [{ id: "a", name: "a.txt", file: new File(["x"], "a") }],
		renamed: [{ id: "b", name: "b.txt" }],
		removed: ["old"],
	};
	await act(async () => {
		expect(
			await form.result.current.submit({ ...typed, files: changes }, done),
		).toBe(true);
	});
	expect(order).toEqual(["upload", "rename", "remove", "edit"]);
	// A next try would not find this file any more.
	expect(removed.mock.calls).toEqual([["old"]]);
});

test("whoever only changed files does not send an edit of the Item", async () => {
	const form = openedForm();
	const change = {
		...typed,
		data: null,
		files: { ...files, removed: ["old"] },
	};
	await act(async () => {
		expect(await form.result.current.submit(change, done)).toBe(true);
	});
	expect(updateItem).not.toHaveBeenCalled();
	expect(success.mock.calls).toEqual([["item_changes_saved"]]);
});

test("no file is touched when Core refuses the rest of the form", async () => {
	checkItem.mockImplementationOnce(async () => {
		throw new Error("refused");
	});
	const form = openedForm();
	const change = { ...typed, files: { ...files, removed: ["old"] } };
	await expect(form.result.current.submit(change, done)).rejects.toThrow();
	expect(remove).not.toHaveBeenCalled();
	expect(form.result.current.item).not.toBeNull();
});
