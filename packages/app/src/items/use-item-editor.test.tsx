import { afterEach, expect, mock, test } from "bun:test";
import { RuntimeRequestError } from "@bittery/client-runtime/client";
import type { RuntimeListItem } from "@bittery/client-runtime/presentation";
import { act, cleanup, renderHook } from "@testing-library/react";
import type { ItemChange } from "./entry/use-entry-form";

const updateItem = mock(
	async (_input: object): Promise<object> => ({
		type: "accepted",
	}),
);
const moveItem = mock(async (_input: object) => {});
const checkItem = mock(async (_input: object) => {});
const dropDraft = mock(async (_accountId: string) => {});
const success = mock((_message: string) => {});
const failed = mock((_message: string, _options: object) => {});
let vaults = [{ id: "vault" }];
let items: object[] = [];
/** The Items as Core shows them at this moment. */
let projections: object[] = [];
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
	useRuntimeClient: () => ({
		dropDraft,
		items: () => ({
			getSnapshot: () => ({ state: "ready", value: { items: projections } }),
		}),
	}),
	useRuntimeTravelMode: () => ({ state: "ready", value: { isOn } }),
}));
mock.module("./items-provider", () => ({
	useItems: () => ({
		accountId: "account",
		items,
		vaultById: new Map(vaults.map((vault) => [vault.id, vault])),
	}),
}));
mock.module("../runtime/use-runtime-item-mutations", () => ({
	useUpdateItem: () => ({ mutateAsync: updateItem, isPending: false }),
	useCheckItem: () => ({ mutateAsync: checkItem }),
	useMoveItem: () => ({ mutateAsync: moveItem }),
}));
const upload = mock(async ({ name }: { name: string; vaultId?: string }) => ({
	attachmentId: name,
}));
const rename = mock(async (_input: object) => {});
const remove = mock(async (_file: object) => {});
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
	items = [];
	projections = [];
	isOn = false;
	for (const spy of [
		updateItem,
		checkItem,
		moveItem,
		dropDraft,
		moved,
		success,
		failed,
		upload,
		rename,
		remove,
		stored,
		renamed,
		removed,
	])
		spy.mockClear();
});

const shown = {
	id: "item",
	accountId: "account",
	vaultId: "vault",
	title: "Shop",
	projection: {
		accountId: "account",
		itemId: "item",
		vaultId: "vault",
		data: { category: "login", data: { title: "Shop" } },
		favorite: false,
		changedBy: { type: "you" },
		status: "authoritative",
		editGuard: { contentId: "as it was", itemId: "item", vaultId: "vault" },
		createdAt: "2026-01-01",
		updatedAt: "2026-01-01",
	},
} as RuntimeListItem;
const files = { added: [], renamed: [], removed: [] };
const typed: ItemChange = {
	data: { title: "Typed" },
	removedPasskeys: [],
	files,
	vaultId: "vault",
	moved: null,
};
const stored = mock((_id: string, _storedId: string) => {});
const removed = mock((_id: string) => {});
const renamed = mock((_id: string, _name: string) => {});
const moved = mock((_as: object) => {});
const done = { stored, renamed, removed, moved };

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
		[
			{
				item: shown.projection,
				data: typed.data,
				removedPasskeys: [],
				targetVaultId: "vault",
			},
		],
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

test("an Item that also goes to another Vault is one change, and its files follow it", async () => {
	const order: string[] = [];
	updateItem.mockImplementationOnce(async () => {
		order.push("edit");
		return { type: "accepted" };
	});
	moved.mockImplementationOnce(() => void order.push("moved"));
	upload.mockImplementationOnce(async () => {
		order.push("upload");
		return { attachmentId: "stored-a" };
	});
	const form = openedForm();
	const changes = {
		added: [{ id: "a", name: "a.txt", file: new File(["x"], "a") }],
		renamed: [{ id: "b", name: "b.txt" }],
		removed: ["old"],
	};
	const change = { ...typed, files: changes, vaultId: "other" };
	await act(async () => {
		expect(await form.result.current.submit(change, done)).toBe(true);
	});
	expect(order).toEqual(["edit", "moved", "upload"]);
	expect(updateItem.mock.calls[0]?.[0]).toMatchObject({
		data: typed.data,
		targetVaultId: "other",
	});
	expect(moveItem).not.toHaveBeenCalled();
	// Core lets no file into any other Vault than this one.
	for (const work of [upload, rename, remove])
		expect(work.mock.calls[0]?.[0]).toMatchObject({ vaultId: "other" });
	// Whoever asked for it says where the Item is now.
	expect(success).not.toHaveBeenCalled();
	expect(form.result.current.item).toBeNull();
});

test("whoever only chose another Vault and a file moves the Item first", async () => {
	const form = openedForm();
	const change = {
		...typed,
		data: null,
		files: { ...files, removed: ["old"] },
		vaultId: "other",
	};
	await act(async () => {
		expect(await form.result.current.submit(change, done)).toBe(true);
	});
	expect(updateItem).not.toHaveBeenCalled();
	expect(moveItem).toHaveBeenCalledTimes(1);
	expect(remove).toHaveBeenCalledTimes(1);
});

test("a file that does not follow keeps the form open for the next try", async () => {
	upload.mockImplementationOnce(async () => {
		throw new Error("offline");
	});
	const form = openedForm();
	const added = [{ id: "a", name: "a.txt", file: new File(["x"], "a") }];
	const change = { ...typed, files: { ...files, added }, vaultId: "other" };
	const mine = {
		itemId: "item",
		vaultId: "other",
		editGuard: { contentId: "mine" },
	};
	projections = [mine];
	await act(async () => {
		expect(await form.result.current.submit(change, done)).toBe(false);
	});
	expect(failed.mock.calls[0]?.[0]).toBe("files_left_title");
	// It stays where it stands on the page, and still belongs to the Item as it was.
	expect(form.result.current.item).toBe(shown);

	// Meanwhile somebody else has changed the Item there.
	const theirs = { ...mine, editGuard: { contentId: "theirs" } };
	items = [{ ...shown, vaultId: "other", projection: theirs }];
	form.rerender();
	const [[as]] = moved.mock.calls as [[ItemChange["moved"]]];
	await act(async () => {
		const again = { ...change, moved: as };
		expect(await form.result.current.submit(again, done)).toBe(true);
	});
	// What somebody writes now belongs to what this form has saved. Core asks which version counts.
	expect(updateItem.mock.calls[1]?.[0]).toMatchObject({
		item: mine,
		targetVaultId: "other",
	});
	expect(upload.mock.calls.map(([{ vaultId }]) => vaultId)).toEqual([
		"other",
		"other",
	]);
	expect(form.result.current.item).toBeNull();
});

test("a move that the Server refuses ends the form, and its file goes nowhere", async () => {
	upload.mockImplementationOnce(async () => {
		throw new RuntimeRequestError("NOT_APPLIED", "refused");
	});
	const form = openedForm();
	const added = [{ id: "a", name: "a.txt", file: new File(["x"], "a") }];
	const change = { ...typed, files: { ...files, added }, vaultId: "other" };
	await act(async () => {
		expect(await form.result.current.submit(change, done)).toBe(false);
	});
	expect(failed.mock.calls).toEqual([
		["unsaved_status", { description: "form_kept_files" }],
	]);
	expect(upload).toHaveBeenCalledTimes(1);
	expect(form.result.current.item).toBeNull();
	expect(dropDraft.mock.calls).toEqual([["account"]]);
});

test("a file that somebody else has deleted meanwhile says nothing about the rest", async () => {
	rename.mockImplementationOnce(async () => {
		throw new RuntimeRequestError("AUTHORITY_MISSING", "gone");
	});
	const form = openedForm();
	const renamed = [{ id: "b", name: "b.txt" }];
	const change = { ...typed, files: { ...files, renamed }, vaultId: "other" };
	await act(async () => {
		expect(await form.result.current.submit(change, done)).toBe(false);
	});
	expect(failed.mock.calls[0]?.[0]).toBe("files_left_name");
	expect(form.result.current.item).toBe(shown);
});

test("only the files that are missing are counted, and what is done is not done again", async () => {
	upload.mockImplementationOnce(async () => ({ attachmentId: "stored-a" }));
	upload.mockImplementationOnce(async () => {
		throw new Error("offline");
	});
	const form = openedForm();
	const added = ["a", "b"].map((id) => ({
		id,
		name: `${id}.txt`,
		file: new File(["x"], id),
	}));
	const change = { ...typed, files: { ...files, added }, vaultId: "other" };
	await act(async () => {
		expect(await form.result.current.submit(change, done)).toBe(false);
	});
	expect(failed.mock.calls[0]?.[0]).toBe("files_left_title");

	rename.mockImplementationOnce(async () => {});
	rename.mockImplementationOnce(async () => {
		throw new Error("offline");
	});
	const names = ["c", "d"].map((id) => ({ id, name: `${id}.txt` }));
	const again = { ...change, files: { ...files, renamed: names } };
	await act(async () => {
		expect(await form.result.current.submit(again, done)).toBe(false);
	});
	expect(renamed.mock.calls).toEqual([["c", "c.txt"]]);
});

test("after a move that was refused later, nothing goes to the Vault that the Item is in", async () => {
	const added = [{ id: "a", name: "a.txt", file: new File(["x"], "a") }];
	const theirs = { itemId: "item", editGuard: { contentId: "theirs" } };
	const back = { ...shown, projection: theirs };
	// Without its Item, the change that was not saved stands in its place.
	const unsaved = { ...shown, vaultId: "other", unsaved: { reason: "gone" } };
	for (const row of [back, unsaved])
		for (const data of [typed.data, null]) {
			updateItem.mockClear();
			if (data)
				updateItem.mockImplementationOnce(async () => ({
					type: "itemEditNotSaved",
					operationId: "edit",
					rejectionCode: "item_version_conflict",
				}));
			items = [row];
			const form = openedForm();
			const change = {
				...typed,
				data,
				files: { ...files, added, removed: ["old"] },
				vaultId: "other",
				moved: { ...shown.projection, vaultId: "other" },
			};
			await act(async () => {
				expect(await form.result.current.submit(change, done)).toBe(false);
			});
			// What somebody has written since is kept for the Vault that they have chosen.
			expect(updateItem.mock.calls.map(([input]) => input)).toEqual(
				data
					? [
							{
								item: shown.projection,
								data,
								removedPasskeys: [],
								targetVaultId: "other",
							},
						]
					: [],
			);
			expect(form.result.current.item).toBeNull();
			form.unmount();
		}
	expect(failed.mock.calls.map(([message]) => message)).toEqual(
		Array(4).fill("unsaved_status"),
	);
	for (const work of [upload, remove, moveItem])
		expect(work).not.toHaveBeenCalled();
});

test("no file goes anywhere when the change was not saved", async () => {
	updateItem.mockImplementationOnce(async () => ({
		type: "itemEditNotSaved",
		operationId: "edit",
		rejectionCode: "item_version_conflict",
	}));
	const form = openedForm();
	const change = {
		...typed,
		files: { ...files, removed: ["old"] },
		vaultId: "other",
	};
	await act(async () => {
		expect(await form.result.current.submit(change, done)).toBe(false);
	});
	expect(remove).not.toHaveBeenCalled();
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
	for (const work of [upload, rename, remove])
		expect(work.mock.calls[0]?.[0]).toMatchObject({ vaultId: "vault" });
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
	await expect(form.result.current.submit(change, done)).rejects.toThrow(
		"refused",
	);
	expect(checkItem.mock.calls).toEqual([
		[{ item: shown.projection, data: typed.data }],
	]);
	expect(remove).not.toHaveBeenCalled();
	expect(updateItem).not.toHaveBeenCalled();
	expect(form.result.current.item).not.toBeNull();
});
