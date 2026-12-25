import { afterEach, expect, test } from "bun:test";
import { act, cleanup, fireEvent, screen } from "@testing-library/react";
import { openAccounts } from "../testing/open-account";

const { Toaster, toast } = await import("@bittery/ui");
const { messagesAbout, useToast } = await import("./messages");

afterEach(() => {
	cleanup();
	toast.dismiss();
});

/** Says at once and later that "Bakery" is in the Trash, like an answer that takes its time. */
function Page({ onReady }: { onReady: (sayLater: () => void) => void }) {
	const say = useToast();
	return (
		<button
			type="button"
			onClick={() => {
				say("Bakery is in the Trash");
				onReady(() => say("Bakery is back"));
			}}
		>
			Delete
		</button>
	);
}

async function pressed() {
	const account = await openAccounts("mine", "other");
	let sayLater = () => {};
	account.render(
		<>
			<Page
				onReady={(say) => {
					sayLater = say;
				}}
			/>
			<Toaster />
		</>,
	);
	fireEvent.click(screen.getByText("Delete"));
	await shown();
	return { ...account, sayLater: () => act(async () => sayLater()) };
}
/** Sonner takes a message away after its movement. */
const shown = async () => {
	for (let step = 0; step < 6; step += 1)
		await act(() => new Promise((done) => setTimeout(done, 60)));
};

test("a message goes when its Account is locked, and a late one does not come", async () => {
	const { lock, sayLater, runtime } = await pressed();
	screen.getByText("Bakery is in the Trash");
	await lock();
	await shown();
	expect(screen.queryByText(/Bakery/) === null).toBe(true);
	await sayLater();
	await shown();
	expect(screen.queryByText(/Bakery/) === null).toBe(true);
	await runtime.close();
});

test("another Account sees nothing of it", async () => {
	const { select, sayLater, runtime } = await pressed();
	await select("other");
	await sayLater();
	await shown();
	expect(screen.queryByText(/Bakery/) === null).toBe(true);
	await runtime.close();
});

test("a message about two Accounts stays while somebody looks at the other one", async () => {
	const { select, lock, runtime } = await pressed();
	const about = messagesAbout(runtime, ["mine", "other"]);
	act(() => void about.loading("Moving Cinema"));
	await select("other");
	await shown();
	screen.getByText("Moving Cinema");
	await lock("mine");
	await shown();
	expect(screen.queryByText(/Cinema/) === null).toBe(true);
	await runtime.close();
});
