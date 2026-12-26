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
const saveNewerItems = mock(async (_input: object) => ({ saved: 0, left: 0 }));
const askAboutKey = mock(async (_vault: object) => true);
const success = mock((_message: string) => {});
const failed = mock((_message: string) => {});
let unsaved: UnsavedChange[] = [];
const vault = (id: string, writable: boolean) => ({
	id,
	name: id,
	writable,
	unconfirmedKeyId: null as string | null,
});
const vaults = [vault("Private", true), vault("Read only", false)];
const ui = await import("@bittery/ui");
mock.module("@bittery/ui", () => ({
	...ui,
	toast: { success, error: failed },
}));
const { toast } = await import("@bittery/ui");
mock.module("../frame/messages", () => ({ useToast: () => toast }));
mock.module("@bittery/client-runtime/react", () => ({
	useRuntimeClient: () => ({
		saveUnsavedChange,
		dismissUnsavedChange,
		saveNewerItems,
	}),
	useRuntimeSession: () => ({
		state: "unlocked",
		accountId: "account-1",
		accounts: [
			{ accountId: "account-2", unsavedChanges: 7 },
			{ accountId: "account-1", unsavedChanges: unsaved.length },
		],
	}),
}));
mock.module("./items-provider", () => ({
	useItems: () => ({
		accountId: "account-1",
		items: [],
		unsaved,
		vaults,
		vaultById: new Map(vaults.map((vault) => [vault.id, vault])),
	}),
}));
mock.module("../vaults/vault-key-talk", () => ({
	useVaultKeyTalk: () => askAboutKey,
}));
mock.module("../vaults/delete-vault-question", () => ({
	DeleteVaultQuestion: ({
		vault,
		isOpen,
		wasRefused,
		onAccepted,
	}: {
		vault: { name: string };
		isOpen: boolean;
		wasRefused?: boolean;
		onAccepted: () => void;
	}) =>
		isOpen && (
			<button type="button" onClick={onAccepted}>
				{`delete ${vault.name}${wasRefused ? ", which has more" : ""}`}
			</button>
		),
}));
mock.module("../vaults/vault-look", () => ({
	useVaultChoices: (all: { id: string; name: string }[]) =>
		all.map(({ id, name }) => ({ value: id, label: name })),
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
	for (const spy of [
		saveUnsavedChange,
		dismissUnsavedChange,
		saveNewerItems,
		askAboutKey,
		success,
		failed,
	])
		spy.mockClear();
	for (const each of vaults) each.unconfirmedKeyId = null;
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

	test("leads back to the question when more was in a Vault than the person knew", async () => {
		const [row] = opened({ ...deletion, rejectionCode: "vault_has_changed" });
		fireEvent.click(row?.getByText("unsaved_action_ask_again") as HTMLElement);
		expect(dismissUnsavedChange).not.toHaveBeenCalled();
		// The Vault will be deleted anew, so nothing is left to say about the first time.
		fireEvent.click(screen.getByText("delete Private, which has more"));
		await waitFor(() =>
			expect(dismissUnsavedChange.mock.calls).toEqual([
				[{ accountId: "account-1", operationId: "deletion" }],
			]),
		);
	});
});

describe("What a Server has lost", () => {
	const lost = (index: number, vaultId = "Private"): UnsavedChange => ({
		...edit,
		operationId: `lost-${index}`,
		vaultId,
		rejectionCode: "server_is_older",
		items: [{ itemId: `item-${index}`, title: `Entry ${index}` }],
	});
	const hundreds = Array.from({ length: 300 }, (_, index) => lost(index));

	test("goes back with one press of a button, however much it is", async () => {
		unsaved = [...hundreds, deletion];
		saveNewerItems.mockImplementationOnce(async () => ({
			saved: 300,
			left: 0,
		}));
		render(<UnsavedChangesNotice />);
		const status = within(screen.getByRole("status"));
		status.getByText("newer_title_plural 300");
		status.getByText("newer_text");
		status.getByText("unsaved_notice");

		fireEvent.click(screen.getByText("newer_save_all"));
		await waitFor(() =>
			expect(success).toHaveBeenCalledWith("newer_toast_saved_plural 300"),
		);
		expect(saveNewerItems.mock.calls).toEqual([
			[{ accountId: "account-1", vaultId: undefined }],
		]);
		expect(screen.queryByTestId("unsaved-changes-dialog")).toBeNull();
	});

	test("does not fill the page, and shows single ones only on demand", () => {
		unsaved = [...hundreds].reverse();
		render(<UnsavedChangesNotice />);
		fireEvent.click(screen.getByText("unsaved_notice_action"));
		expect(screen.queryAllByTestId("unsaved-change")).toHaveLength(0);
		fireEvent.click(screen.getByText("newer_show"));
		const rows = screen.getAllByTestId("unsaved-change");
		expect(rows).toHaveLength(30);
		// The reason is said once for all of them.
		expect(rows.map((row) => row.querySelector("p")?.textContent)).toEqual(
			Array.from({ length: 30 }, (_, index) => `Entry ${index}`),
		);
		expect(screen.queryByText(/restored from a backup/)).toBeNull();
		screen.getByText("newer_more_plural 270");
	});

	test("asks for a vault when its own is gone", async () => {
		unsaved = [lost(1, "gone"), lost(2, "gone")];
		saveNewerItems.mockImplementationOnce(async () => ({ saved: 0, left: 2 }));
		render(<UnsavedChangesNotice />);
		fireEvent.click(screen.getByText("newer_save_all"));
		const left = within(await screen.findByTestId("newer-items-left"));
		left.getByText("newer_left_vault_plural 2");
		expect(success).not.toHaveBeenCalled();
		fireEvent.click(left.getByText("vault_choose"));
		fireEvent.click(await screen.findByRole("option", { name: /Private/ }));
		await waitFor(() =>
			expect(saveNewerItems).toHaveBeenLastCalledWith({
				accountId: "account-1",
				vaultId: "Private",
			}),
		);
	});

	test("leads to the key that the vault waits for", async () => {
		(vaults[0] as (typeof vaults)[0]).unconfirmedKeyId = "key-2";
		unsaved = [lost(1), lost(2, "gone")];
		saveNewerItems.mockImplementationOnce(async () => ({ saved: 0, left: 2 }));
		render(<UnsavedChangesNotice />);
		fireEvent.click(screen.getByText("newer_save_all"));
		const left = within(await screen.findByTestId("newer-items-left"));
		left.getByText(/^newer_left_key/);
		fireEvent.click(left.getByText("key_notice_ask"));
		await waitFor(() => expect(saveNewerItems).toHaveBeenCalledTimes(2));
		expect(askAboutKey).toHaveBeenCalledWith(vaults[0]);
	});
});
