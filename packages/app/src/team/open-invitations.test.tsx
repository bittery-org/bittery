import { afterEach, expect, test } from "bun:test";
import {
	cleanup,
	fireEvent,
	openAccounts,
	screen,
	vault,
} from "../testing/open-account";

const { ItemsProvider } = await import("../items/items-provider");
const { OpenInvitations } = await import("./open-invitations");

afterEach(cleanup);

const wish = (name: string) => ({
	vaultId: name,
	name,
	role: "member" as const,
});

test("what somebody chose for an Invitation is still there when it could not be saved", async () => {
	const account = await openAccounts("mine");
	const names = ["Office", "Sales", "Press"];
	await account.show(
		names.map((name) => vault(name, { vaultType: "team" })),
		[],
	);
	account.render(
		<ItemsProvider>
			<OpenInvitations
				teamId="team"
				invitations={[
					{
						id: "invitation",
						email: "ben@example.test",
						invitedBy: "Ada",
						role: "member",
						status: "pending",
						createdAt: "2026-12-01T10:00:00Z",
						expiresAt: "2099-12-01T10:00:00Z",
						vaults: names.map(wish),
					} as never,
				]}
			/>
		</ItemsProvider>,
	);
	fireEvent.click(screen.getByTestId("invitation-vaults"));
	await account.settled();
	fireEvent.click(screen.getAllByTestId("member-role")[0] as HTMLElement);
	await account.settled();
	fireEvent.click(screen.getByTestId("member-remove"));
	await account.settled();
	const wishes = () => screen.queryAllByTestId("wished-vault");
	expect(wishes()).toHaveLength(2);

	const save = async () => {
		fireEvent.click(screen.getByText("Save"));
		await account.settled();
	};
	await save();
	await account.answer({
		type: "failed",
		value: { code: "CONNECTION_REQUIRED", message: "offline" },
	});
	await account.settled();
	expect(wishes()).toHaveLength(2);

	await save();
	expect(wishes()[0]?.closest("[inert]")).not.toBeNull();
	expect(account.sent("setTeamInvitationVaults")).toHaveLength(2);
	await account.answer({
		type: "succeeded",
		value: { type: "teamInvitationVaultsSet" } as never,
	});
	await account.settled();
	expect(document.querySelector("[data-open] [data-testid=wished-vault]")).toBe(
		null,
	);
	await account.runtime.close();
});

test("a paired Desktop can withdraw an Invitation but cannot make a broken link", async () => {
	const { PlatformProvider } = await import("../platform");
	const account = await openAccounts("mine");
	await account.show([], []);
	account.render(
		<PlatformProvider
			platform={{
				serverUrl: "https://192.168.10.8:48220",
				usesDesktopServer: true,
				publicApi: () => {
					throw new Error("no connection required");
				},
				openFile: async () => {},
				onLogOut: () => {},
			}}
		>
			<ItemsProvider>
				<OpenInvitations
					teamId="team"
					invitations={[
						{
							id: "one",
							email: "friend@example.test",
							invitedBy: "Ada",
							role: "member",
							status: "pending",
							createdAt: "2026-12-01T10:00:00Z",
							expiresAt: "2099-12-01T10:00:00Z",
							vaults: [],
						} as never,
					]}
				/>
			</ItemsProvider>
		</PlatformProvider>,
	);
	expect(screen.queryByTestId("invitation-new-link")).toBeNull();
	expect(screen.getByTestId("invitation-withdraw")).toBeTruthy();
});
