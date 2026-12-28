import { afterEach, expect, test } from "bun:test";
import type { ApiClient } from "@bittery/api-contract";
import { PlatformProvider } from "../platform";
import {
	cleanup,
	fireEvent,
	openAccounts,
	screen,
	vault,
} from "../testing/open-account";

const { ItemsProvider, useItems } = await import("../items/items-provider");
const { VaultHead } = await import("./vault-head");

afterEach(cleanup);

function Personal() {
	const home = useItems().vaultById.get("Home");
	return home && <VaultHead vault={home} isClosed={false} />;
}

for (const others of [false, true])
	test(
		others
			? "a paired owner can share with teammates"
			: "a paired owner without teammates cannot start sharing a personal Vault",
		async () => {
			const device = await openAccounts("mine");
			Object.assign(device.runtime, {
				readTeamPage: async () => ({
					user: { id: "me" },
					invitations: [],
					members: (others ? ["me", "friend"] : ["me"]).map((userId) => ({
						userId,
						name: userId,
						waitingVaults: [],
					})),
				}),
			});
			await device.show([vault("Home")], []);
			device.render(
				<PlatformProvider
					platform={{
						serverUrl: "https://192.168.1.1:48220",
						usesDesktopServer: true,
						publicApi: () => ({}) as ApiClient,
						openFile: async () => {},
						onLogOut: () => {},
					}}
				>
					<ItemsProvider>
						<Personal />
					</ItemsProvider>
				</PlatformProvider>,
			);
			await device.settled();
			fireEvent.click(await screen.findByTestId("vault-menu-button"));
			await screen.findByTestId("vault-members-button");
			if (others)
				expect(await screen.findByTestId("make-shared-button")).toBeTruthy();
			else expect(screen.queryByTestId("make-shared-button")).toBeNull();
		},
	);
