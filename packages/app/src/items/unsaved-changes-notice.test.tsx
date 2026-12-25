import "../../../../packages/client-runtime/src/testing/jsdom-preload";
import { afterEach, describe, expect, mock, test } from "bun:test";
import { RuntimeRequestError } from "@bittery/client-runtime/client";
import { errorText } from "@bittery/client-runtime/presentation";
import type { UnsavedChange } from "@bittery/client-runtime/protocol";
import {
	cleanup,
	fireEvent,
	render,
	screen,
	waitFor,
	within,
} from "@testing-library/react";

globalThis.Event = window.Event;
globalThis.CustomEvent = window.CustomEvent;
globalThis.NodeFilter = window.NodeFilter;

const saveUnsavedChange = mock(async (_input: object) => {});
const dismissUnsavedChange = mock(async (_input: object) => {});
const success = mock((_message: string) => {});
const failed = mock((_message: string) => {});
let unsaved: UnsavedChange[] = [];
const vault = (id: string, writable: boolean) => ({ id, name: id, writable });
const ui = await import("@bittery/ui");
mock.module("@bittery/ui", () => ({
	...ui,
	toast: { success, error: failed },
}));
const { toast } = await import("@bittery/ui");
mock.module("../frame/messages", () => ({ useToast: () => toast }));
mock.module("@bittery/client-runtime/react", () => ({
	useRuntimeClient: () => ({ saveUnsavedChange, dismissUnsavedChange }),
	useRuntimeSession: () => ({
		state: "unlocked",
		accountId: "account-1",
		accounts: [
			{ accountId: "account-2", unsavedChanges: 7 },
			{ accountId: "account-1", unsavedChanges: unsaved.length },
		],
	}),
	useRuntimeItemsView: () => ({
		accountId: "account-1",
		items: [],
		unsaved,
		vaults: [vault("Private", true), vault("Read only", false)],
	}),
}));
mock.module("@bittery/i18n/react", () => ({
	useI18n: () => ({
		m: new Proxy(
			{},
			{
				get: (_target, key) => (input?: { count: number }) =>
					input ? `${String(key)} ${input.count}` : String(key),
			},
		),
	}),
}));

const { UnsavedChangesNotice } = await import("./unsaved-changes-notice");
const { UnsavedItemBar } = await import("./unsaved-item-bar");

afterEach(() => {
	cleanup();
	for (const spy of [saveUnsavedChange, dismissUnsavedChange, success, failed])
		spy.mockClear();
});

const edit: UnsavedChange = {
	operationId: "edit",
	kind: "updateItem",
	vaultId: "Private",
	acceptedAt: "2026-12-23T00:00:00Z",
	rejectionCode: "item_version_conflict",
	hasContent: true,
	items: [{ itemId: "item-1", title: "Bank" }],
	isQuestion: false,
};
const deletion: UnsavedChange = {
	...edit,
	operationId: "deletion",
	kind: "deleteVault",
	rejectionCode: "vault_access_denied",
	hasContent: false,
	items: [],
};

function opened(...changes: UnsavedChange[]) {
	unsaved = changes;
	render(<UnsavedChangesNotice />);
	fireEvent.click(screen.getByText("unsaved_notice_action"));
	return screen.getAllByTestId("unsaved-change").map((row) => within(row));
}

const imported: UnsavedChange = {
	...edit,
	operationId: "import",
	kind: "importItems",
	rejectionCode: "refused",
	items: ["One", "Two", "Three", "Four"].map((title) => ({
		itemId: title,
		title,
	})),
};
const mark = (change: UnsavedChange) => ({
	operationId: change.operationId,
	rejectionCode: change.rejectionCode,
	itemCount: change.items.length,
});

describe("An entry in the list that was not saved", () => {
	test("is decided about right there", () => {
		unsaved = [edit];
		render(<UnsavedItemBar accountId="account-1" mark={mark(edit)} />);
		screen.getByText("unsaved_action_save");
		screen.getByText("unsaved_action_discard");
	});

	test("leads to the whole import when it belongs to one", () => {
		unsaved = [imported];
		render(<UnsavedItemBar accountId="account-1" mark={mark(imported)} />);
		screen.getByText(/unsaved_import_part 4/);
		expect(screen.queryByText("unsaved_action_save")).toBeNull();
		expect(screen.queryByText("unsaved_action_discard")).toBeNull();

		fireEvent.click(screen.getByText("unsaved_notice_action"));
		const row = within(screen.getByTestId("unsaved-change"));
		row.getByText("One, Two, Three +1 · Import · unsaved_import_count 4");
		row.getByText("unsaved_action_save");
		row.getByText("unsaved_action_discard");
	});
});

describe("The notice about changes that were not saved", () => {
	test("is silent while everything is saved", () => {
		unsaved = [];
		render(<UnsavedChangesNotice />);
		expect(screen.getByRole("status").textContent).toBe("");
		expect(screen.queryByRole("button")).toBeNull();
	});

	test("lists what was changed and why it was refused", () => {
		const rows = opened(edit, deletion);
		rows[0]?.getByText("Bank · Edit");
		rows[0]?.getByText("The item was changed somewhere else in the meantime.");
		rows[1]?.getByText("Private · Delete a vault");
		rows[1]?.getByText("You may no longer manage this vault.");
	});

	test("saves as a new item in a vault the person may write to", async () => {
		const [row] = opened(edit);
		fireEvent.click(row?.getByText("unsaved_action_save") as HTMLElement);
		const targets = await screen.findAllByRole("menuitem");
		expect(targets.map((target) => target.textContent)).toEqual(["Private"]);
		fireEvent.click(targets[0] as HTMLElement);
		await waitFor(() =>
			expect(success).toHaveBeenCalledWith("unsaved_toast_saved"),
		);
		expect(saveUnsavedChange.mock.calls).toEqual([
			[{ accountId: "account-1", operationId: "edit", vaultId: "Private" }],
		]);
	});

	test("asks before it discards something that exists only here", async () => {
		const [row] = opened(edit);
		fireEvent.click(row?.getByText("unsaved_action_discard") as HTMLElement);
		expect(dismissUnsavedChange).not.toHaveBeenCalled();
		const question = await screen.findByTestId("unsaved-discard-dialog");
		fireEvent.click(within(question).getByText("unsaved_action_discard"));
		expect(dismissUnsavedChange.mock.calls).toEqual([
			[{ accountId: "account-1", operationId: "edit" }],
		]);
	});

	test("lets anything else go at once, and says if that did not work", async () => {
		const problem = new RuntimeRequestError("STORAGE_UNAVAILABLE", "full");
		dismissUnsavedChange.mockImplementationOnce(async () => {
			throw problem;
		});
		const [row] = opened(deletion);
		fireEvent.click(row?.getByText("unsaved_action_discard") as HTMLElement);
		await waitFor(() =>
			expect(failed).toHaveBeenCalledWith(errorText(problem)),
		);
	});
});
