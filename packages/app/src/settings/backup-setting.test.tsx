import { afterEach, expect, mock, test } from "bun:test";
import { LOCAL_ORIGIN } from "@bittery/client-runtime/local-origin";
import { act } from "@testing-library/react";
import {
	cleanup,
	fireEvent,
	openAccounts,
	page,
	screen,
} from "../testing/open-account";

const platform = await import("../platform");
mock.module("../platform", () => ({
	...platform,
	usePlatform: () => ({ serverUrl: LOCAL_ORIGIN }),
}));
const { LeavingProvider } = await import("../frame/leaving");
const { SettingsProvider } = await import("./settings-context");
const { BackupSetting } = await import("./backup-setting");

afterEach(() => {
	cleanup();
	page.search = {};
});

test("a move waits for pending changes in every local Account and setup never sees the paper key", async () => {
	page.search = { setting: "backups" };
	const account = await openAccounts("mine", "another");
	const status = {
		enabled: false,
		lastBackup: null as string | null,
		externalDatabase: false,
		externalStorage: false,
		externalSecrets: false,
		failed: false,
		stale: false,
	};
	Object.assign(account.runtime, {
		readBackupStatus: async () => ({ ...status }),
	});
	const accounts = account.runtime
		.session()
		.getSnapshot()
		.accounts.map((a) => ({
			...a,
			displayIdentity: a.displayIdentity && {
				...a.displayIdentity,
				serverUrl: LOCAL_ORIGIN,
			},
			unsentChanges: a.accountId === "another" ? 2 : 0,
			unsavedChanges: a.accountId === "mine" ? 1 : 0,
		}));
	const publish = (revision: string, pendingLocalChanges?: number) =>
		act(async () => {
			account.transport.publish({
				type: "runtimeStatus",
				value: {
					accountId: null,
					revision,
					closed: false,
					accounts,
					pendingLocalChanges,
				},
			});
			await account.transport.settled();
		});
	await publish("12", 3);
	const move = mock(async () => {});
	const choose = mock(async () => {
		status.enabled = true;
		status.lastBackup = new Date().toISOString();
		return true;
	});
	account.render(
		<LeavingProvider>
			<SettingsProvider>
				<ul>
					<BackupSetting choose={choose} save={async () => {}} move={move} />
				</ul>
			</SettingsProvider>
		</LeavingProvider>,
	);
	await account.settled();
	await screen.findByText(/remaining changes on this computer \(3\)/);
	fireEvent.click(await screen.findByRole("button", { name: "Choose folder" }));
	const transfer = await screen.findByRole<HTMLButtonElement>("button", {
		name: "Move Server",
	});
	expect(choose).toHaveBeenCalledWith("mine");
	expect(screen.queryByLabelText("Backup key")).toBeNull();
	expect(transfer.disabled).toBe(true);
	fireEvent.click(transfer);
	expect(move).not.toHaveBeenCalled();
	// During Travel mode Core withholds the count for a hidden Operation.
	// The per-Account counters serve other workflows and must not be added here.
	await publish("13");
	await screen.findByText(/Cannot confirm that all changes reached the Server/);
	expect(screen.queryByText(/Travel mode/i)).toBeNull();
	expect(screen.queryByText(/remaining changes on this computer/)).toBeNull();
	expect(transfer.disabled).toBe(true);
	fireEvent.click(transfer);
	expect(move).not.toHaveBeenCalled();
	await publish("14", 0);
	expect(transfer.disabled).toBe(false);
	fireEvent.click(transfer);
	await account.settled();
	expect(move).toHaveBeenCalledWith("mine");
	await account.runtime.close();
});
