import assert from "node:assert/strict";
import test from "node:test";
import { getTeamPageAccess } from "./team-access.ts";

test("without a plan an owner invites nobody and can still take access away", () => {
	const access = getTeamPageAccess({
		userRole: "owner",
		entitlements: { teamManagement: false },
	});

	assert.deepEqual(access, {
		canEditProfile: true,
		teamManagementEnabled: false,
		canManageTeam: false,
		canEndAccess: true,
	});
});

test("family or team owner can manage the team when team management entitlement is enabled", () => {
	const access = getTeamPageAccess({
		userRole: "owner",
		entitlements: { teamManagement: true },
	});

	assert.deepEqual(access, {
		canEditProfile: true,
		teamManagementEnabled: true,
		canManageTeam: true,
		canEndAccess: true,
	});
});

test("team members stay read-only even when the entitlement is enabled", () => {
	const access = getTeamPageAccess({
		userRole: "member",
		entitlements: { teamManagement: true },
	});

	assert.deepEqual(access, {
		canEditProfile: false,
		teamManagementEnabled: true,
		canManageTeam: false,
		canEndAccess: false,
	});
});

test("self-hosted owners can manage the team when the entitlement is enabled", () => {
	const access = getTeamPageAccess({
		userRole: "owner",
		entitlements: { teamManagement: true },
	});

	assert.deepEqual(access, {
		canEditProfile: true,
		teamManagementEnabled: true,
		canManageTeam: true,
		canEndAccess: true,
	});
});
