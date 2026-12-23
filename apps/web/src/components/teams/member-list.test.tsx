import "../../../../../packages/client-runtime/src/testing/jsdom-preload";
import { afterEach, describe, expect, mock, test } from "bun:test";
import { cleanup, render } from "@testing-library/react";

const react = await import("@bittery/client-runtime/react");
mock.module("@bittery/client-runtime/react", () => ({
	...react,
	useRuntimeRemoveTeamMember: () => ({
		mutate: () => {},
		isPending: false,
		isPendingFor: () => false,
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
mock.module("@/providers/transitional-sync-provider", () => ({
	useQueryInvalidator: () => ({ invalidateTeam: async () => {} }),
}));

const { MemberList } = await import("./member-list");

afterEach(cleanup);

const member = (userId: string, skippedVaults: string[]) => ({
	userId,
	name: userId,
	email: `${userId}@example.com`,
	role: "member" as const,
	joinedAt: "2026-01-01T00:00:00Z",
	skippedVaults,
});

describe("The list of Team members", () => {
	test("names the Vaults somebody joined without", () => {
		const view = render(
			<MemberList
				teamId="team-1"
				members={[member("ann", ["Finance", "Hosting"]), member("ben", [])]}
				canManageMembers
			/>,
		);
		expect(
			view.getAllByRole("status").map((notice) => notice.textContent),
		).toEqual(["team_members_skipped_vaults: Finance, Hosting"]);
	});
});
