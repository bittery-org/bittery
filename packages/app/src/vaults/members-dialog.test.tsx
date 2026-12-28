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
const confirmVaultMembers = mock(async (_input: object) => {});
const runtime = await import("@bittery/client-runtime/react");
mock.module("@bittery/client-runtime/react", () => ({
	...runtime,
	useRuntimeClient: () => ({ confirmVaultMembers }),
}));
mock.module("../frame/messages", () => ({ useToast: () => () => {} }));
mock.module("./member-role", () => ({
	MemberRole: () => null,
	RemoveFromVault: () => null,
}));
mock.module("../team/former-member-notice", () => ({
	FormerMemberNotices: () => null,
}));
const { MembersDialog } = await import("./members-dialog");

afterEach(cleanup);

const open = (
	role: RuntimeVaultOption["role"],
	more: Partial<RuntimeVaultOption> = {},
) => {
	const vault = {
		accountId: "lena",
		id: "club",
		name: "Club",
		type: "team",
		role,
		members: [],
		...more,
	};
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

test("the person confirms whom they were shown, and nobody else", async () => {
	const person = (userId: string, name: string, isUnconfirmed: boolean) => ({
		userId,
		name,
		email: `${userId}@example.test`,
		role: "member" as const,
		isYou: false,
		isUnconfirmed,
	});
	const members = [
		person("jonas", "Jonas Brandt", false),
		person("mila", "Mila Brandt", true),
	];
	// Without a new key to come it makes no difference, so nobody is asked.
	open("owner", { members, needsNewKey: false });
	expect(screen.queryByText("That is right") === null).toBe(true);
	cleanup();

	open("owner", { members, needsNewKey: true });
	screen.getByText("Mila Brandt: do they belong in this vault?");
	await act(async () => fireEvent.click(screen.getByText("That is right")));
	expect(confirmVaultMembers.mock.calls).toEqual([
		[{ accountId: "lena", vaultId: "club", userIds: ["mila"] }],
	]);
});
