import { afterEach, expect, mock, test } from "bun:test";
import type { RuntimeVaultOption } from "@bittery/client-runtime/presentation";
import { I18nProvider } from "@bittery/i18n/react/browser";
import { Dialog } from "@bittery/ui";
import {
	act,
	cleanup,
	fireEvent,
	render,
	screen,
} from "@testing-library/react";

const give = mock(async (_gift: object) => {});
const team = await import("../team/use-team");
mock.module("../team/use-team", () => ({
	...team,
	TEAM_KEYS: [],
	useTeam: () => ({
		data: {
			members: Array.from({ length: 12 }, (_, index) => ({
				userId: `user-${index}`,
				// The Server does not go by the name.
				name: index < 2 ? "Zoe Example" : "Alex Example",
				email: `alex${index}@example.test`,
				waitingVaults: [],
			})),
		},
	}),
}));
mock.module("./give-access", () => ({
	useGiveAccess: () => ({ give, isGiving: () => false }),
}));
mock.module("./remembered-here", () => ({
	useStrangers: () => ({ strangersIn: () => [], acceptStrangers() {} }),
}));
mock.module("../team/former-member-notice", () => ({
	FormerMemberNotices: () => null,
}));
const { MembersDialog } = await import("./members-dialog");

afterEach(cleanup);

const open = (role: RuntimeVaultOption["role"]) => {
	const vault = { id: "club", name: "Club", type: "team", role, members: [] };
	render(
		<Dialog open>
			<MembersDialog
				vault={vault as unknown as RuntimeVaultOption}
				onClose={() => {}}
			/>
		</Dialog>,
		{ wrapper: I18nProvider },
	);
};

test("only whoever manages the Vault can add people", () => {
	open("member");
	expect(screen.queryByText("Add people") === null).toBe(true);
	cleanup();
	open("admin");
	screen.getByText("Add people");
});

test("people with the same name are told apart, and get the chosen role", async () => {
	open("owner");
	await act(async () => fireEvent.click(screen.getByText("Add people")));
	const names = screen.getAllByRole("option").map((one) => one.textContent);
	expect(names[0]).toContain("Alex");
	expect(names.at(-1)).toContain("Zoe");
	fireEvent.click(screen.getByRole("option", { name: /alex7@example/ }));
	fireEvent.click(screen.getByRole("radio", { name: "Read-only" }));
	await act(async () =>
		fireEvent.click(screen.getByRole("button", { name: "Add" })),
	);
	expect(give.mock.calls).toMatchObject([
		[
			{
				people: [{ userId: "user-7" }],
				vaults: [{ vaultId: "club", role: "read-only" }],
			},
		],
	]);
});
