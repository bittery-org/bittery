import "../../../../../packages/client-runtime/src/testing/jsdom-preload";
import { afterEach, describe, expect, mock, test } from "bun:test";
import { cleanup, fireEvent, render } from "@testing-library/react";

const give = mock((_input: object) => {});
const react = await import("@bittery/client-runtime/react");
mock.module("@bittery/client-runtime/react", () => ({
	...react,
	useRuntimeRemoveTeamMember: () => ({
		mutate: () => {},
		isPending: false,
		isPendingFor: () => false,
	}),
	useRuntimeGiveAccess: () => ({ mutate: give, isPending: false }),
	useRuntimeKeyWords: (userId: string | null) => ({
		status: "ready",
		data: { de: [`Wort-${userId}`], en: [`word-${userId}`] },
	}),
}));
mock.module("@/providers/i18n-provider", () => ({
	useI18n: () => ({
		m: new Proxy(
			{},
			{
				get: (_target, key) => (values?: Record<string, unknown>) =>
					values?.vaults ? `${String(key)}: ${values.vaults}` : String(key),
			},
		),
	}),
}));

const { MemberList } = await import("./member-list");

afterEach(cleanup);

const member = (userId: string, vaults: string[]) => ({
	userId,
	name: userId,
	email: `${userId}@example.com`,
	role: "member" as const,
	joinedAt: "2026-01-01T00:00:00Z",
	waitingVaults: vaults.map((name) => ({
		vaultId: name.toLowerCase(),
		name,
		role: "read-only" as const,
	})),
});

describe("The list of Team members", () => {
	test("gives somebody the Vaults they wait for with one click", () => {
		const ann = member("ann", ["Finance", "Hosting"]);
		const view = render(
			<MemberList
				teamId="team-1"
				members={[ann, member("ben", [])]}
				canManageMembers
			/>,
		);
		expect(view.getByRole("status").textContent).toBe(
			"team_members_waiting_vaults: Finance (vaults_common_role_read_only), Hosting (vaults_common_role_read_only)",
		);
		// Whoever gives access sees the words of that person. For the others they are a click away.
		expect(view.getByText("Wort-ann")).toBeTruthy();
		expect(view.queryByText("Wort-ben")).toBeNull();
		expect(give).not.toHaveBeenCalled();
		fireEvent.click(view.getByText("team_members_action_give_access"));
		expect(give.mock.calls[0]?.[0]).toEqual({
			userIds: ["ann"],
			vaults: ann.waitingVaults,
		});
	});
});
