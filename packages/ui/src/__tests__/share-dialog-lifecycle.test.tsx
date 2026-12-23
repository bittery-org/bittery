import { afterEach, describe, expect, mock, test } from "bun:test";
import type { DecryptedItem } from "@bittery/shared/types";
import {
	act,
	cleanup,
	fireEvent,
	render,
	screen,
} from "@testing-library/react";
import { useState } from "react";
import type { CreatedShare } from "../components/sharing/share-item-dialog";

mock.module("@bittery/i18n/react", () => ({
	useI18n: () => ({
		m: new Proxy(
			{},
			{
				get: (_target, key) => () => String(key),
			},
		),
	}),
}));

const { ShareItemDialog } = await import(
	"../components/sharing/share-item-dialog"
);

const item = {
	id: "item-a",
	title: "Item A",
	category: "login",
} as DecryptedItem;

function deferred<T>() {
	let resolve!: (value: T) => void;
	const promise = new Promise<T>((next) => {
		resolve = next;
	});
	return { promise, resolve };
}

afterEach(cleanup);

const link = {
	accountId: "account-a",
	itemId: "item-a",
	shareUrl: "https://share.test/a#secret-a",
};

function requestLink() {
	fireEvent.click(screen.getByTestId("share-create-button"));
	fireEvent.click(
		screen.getByRole("button", {
			name: "sharing_item_dialog_confirm_action_confirm",
		}),
	);
}

/** The dialog with a button that opens it and one that shows another Item in it. */
function Host({
	create,
}: {
	create: () => Promise<CreatedShare | { problem: string }>;
}) {
	const [open, setOpen] = useState(true);
	const [shown, setShown] = useState({ accountId: "account-a", item });
	return (
		<>
			<button type="button" onClick={() => setOpen(true)}>
				open
			</button>
			<button
				type="button"
				onClick={() =>
					setShown({ accountId: "account-b", item: { ...item, id: "item-b" } })
				}
			>
				select-b
			</button>
			<ShareItemDialog
				accountId={shown.accountId}
				item={shown.item}
				onCreateShare={create}
				open={open}
				onOpenChange={setOpen}
			/>
		</>
	);
}

describe("Share dialog", () => {
	test("a link that arrives after closing is there when the dialog opens again", async () => {
		const creation = deferred<CreatedShare>();
		render(<Host create={() => creation.promise} />);
		requestLink();
		fireEvent.click(
			screen.getByRole("button", { name: "sharing_item_dialog_action_cancel" }),
		);
		await act(async () => creation.resolve(link));
		expect(screen.queryByTestId("share-link-value")).toBeNull();

		fireEvent.click(screen.getByRole("button", { name: "open" }));
		expect(screen.getByTestId("share-link-value").getAttribute("value")).toBe(
			link.shareUrl,
		);
	});

	test("a link for Account and Item A never shows under B", async () => {
		const creation = deferred<CreatedShare>();
		render(<Host create={() => creation.promise} />);
		requestLink();
		fireEvent.click(
			screen.getByRole("button", { name: "select-b", hidden: true }),
		);
		await act(async () => creation.resolve(link));

		expect(screen.queryByTestId("share-link-value")).toBeNull();
	});

	test("a failure stays readable in the dialog until the next attempt", async () => {
		let attempts = 0;
		const create = async () => {
			attempts += 1;
			if (attempts === 1) return { problem: "A connection is needed" };
			return link;
		};
		render(<Host create={create} />);
		requestLink();
		await act(async () => {});
		expect(screen.getByRole("alert").textContent).toBe(
			"A connection is needed",
		);

		requestLink();
		await act(async () => {});
		expect(screen.queryByRole("alert")).toBeNull();
		expect(screen.getByTestId("share-link-value")).toBeTruthy();
	});
});
