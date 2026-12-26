import { afterEach, expect, test } from "bun:test";
import {
	cleanup,
	fireEvent,
	openAccounts,
	page,
	screen,
	vault,
} from "../testing/open-account";

const { ItemsProvider } = await import("../items/items-provider");
const { LeavingProvider } = await import("../frame/leaving");
const { SettingsProvider } = await import("./settings-context");
const { PasswordSetting } = await import("./password-setting");
const { TravelSetting } = await import("./travel-setting");
const { ExportSetting } = await import("./export-setting");

afterEach(() => {
	cleanup();
	page.search = {};
});

const write = (id: string, value: string) =>
	fireEvent.change(document.getElementById(id) as HTMLInputElement, {
		target: { value },
	});
const isStill = (element: Element | null) =>
	element?.closest("[inert]") !== null;

test("what somebody has sent stays as it is until the answer is there", async () => {
	for (const [setting, form, request, fill, field] of [
		[
			"password",
			"password-form",
			"changeCredentials",
			() => {
				write("password-current", "the old words");
				write("password-next", "a good new sentence");
				write("password-again", "a good new sentence");
			},
			() => document.getElementById("password-next"),
		],
		[
			"travel",
			"travel-form",
			"enableTravelMode",
			() => {},
			() => screen.getByTestId("choose-vaults-button"),
		],
		[
			"export",
			"export-form",
			"exportVaults",
			() => write("export-password", "the old words"),
			() => document.getElementById("export-password"),
		],
	] as const) {
		page.search = { setting };
		const account = await openAccounts("mine");
		await account.show(
			[vault("Home"), vault("Office", { vaultType: "team" })],
			[],
		);
		account.render(
			<ItemsProvider>
				<LeavingProvider>
					<SettingsProvider>
						<ul>
							<PasswordSetting />
							<TravelSetting />
							<ExportSetting />
						</ul>
					</SettingsProvider>
				</LeavingProvider>
			</ItemsProvider>,
		);
		await account.settled();
		fill();
		expect(isStill(field())).toBe(false);
		fireEvent.submit(screen.getByTestId(form));
		await account.settled();
		expect(account.sent(request)).toHaveLength(1);
		expect([setting, isStill(field())]).toEqual([setting, true]);
		// Whoever does not want to wait for a long download can stop it.
		if (setting === "export")
			expect(isStill(screen.getByRole("button", { name: "Cancel" }))).toBe(
				false,
			);
		cleanup();
		await account.runtime.close();
	}
});
