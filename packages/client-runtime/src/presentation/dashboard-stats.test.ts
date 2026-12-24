import { describe, expect, test } from "bun:test";
import type { ItemsProjection } from "../../generated/runtime-protocol/contract";
import { LOADING_SESSION, type RuntimeSessionSnapshot } from "../client";
import {
	dashboardTeamCount,
	deriveDashboardStats,
	deriveDashboardVaults,
} from "./dashboard-stats";
import { deriveRuntimeItemsView } from "./items";

const UNLOCKED = {
	...LOADING_SESSION,
	state: "unlocked",
	accountId: "account-1",
} as RuntimeSessionSnapshot;

function item(
	itemId: string,
	vaultId: string,
	deletedAt?: string,
): ItemsProjection["items"][number] {
	return {
		itemId,
		accountId: "account-1",
		vaultId,
		status: "authoritative",
		favorite: false,
		createdAt: "2026-09-25T00:00:00Z",
		updatedAt: "2026-09-25T00:00:00Z",
		changedBy: { type: "you" as const },
		...(deletedAt ? { deletedAt } : {}),
		data: { category: "login", data: { title: itemId } },
	};
}

function vault(vaultId: string, vaultType: "personal" | "team" = "personal") {
	return {
		vaultId,
		name: vaultId,
		vaultType,
		role: "owner" as const,
		keyRotationDue: false,
		members: [],
		color: "teal" as const,
	};
}

function stats(
	projection: Omit<
		ItemsProjection,
		"accountId" | "replicaRevision" | "nextVaultColor" | "lastUsed"
	>,
) {
	return deriveDashboardStats(
		deriveRuntimeItemsView(UNLOCKED, {
			state: "ready",
			value: {
				accountId: "account-1",
				replicaRevision: "1",
				nextVaultColor: "teal",
				lastUsed: { items: {}, vaults: {} },
				...projection,
			},
		}),
	);
}

describe("the Dashboard's Vault and Item counts", () => {
	test("an Account with no Vaults and no Items counts none", () => {
		expect(stats({ vaults: [], items: [] })).toEqual({
			vaultCount: 0,
			itemCount: 0,
		});
	});

	test("a deleted Item is in the Trash, not in the count", () => {
		expect(
			stats({
				vaults: [vault("vault-1")],
				items: [
					item("active", "vault-1"),
					item("trashed", "vault-1", "2026-09-25T12:00:00Z"),
				],
			}),
		).toEqual({ vaultCount: 1, itemCount: 1 });
	});

	test("every Vault counts, and so does every Item in any of them", () => {
		expect(
			stats({
				vaults: [
					vault("personal-1"),
					vault("team-1", "team"),
					vault("empty-1", "team"),
				],
				items: [
					item("a", "personal-1"),
					item("b", "team-1"),
					item("c", "team-1"),
					item("d", "team-1", "2026-09-25T12:00:00Z"),
				],
			}),
		).toEqual({ vaultCount: 3, itemCount: 3 });
	});

	test("a view that is not ready counts nothing rather than guessing", () => {
		expect(
			deriveDashboardStats(
				deriveRuntimeItemsView(
					{ ...UNLOCKED, state: "locked" } as RuntimeSessionSnapshot,
					{ state: "idle" },
				),
			),
		).toEqual({ vaultCount: 0, itemCount: 0 });
	});
});

function vaults(
	projection: Omit<
		ItemsProjection,
		"accountId" | "replicaRevision" | "nextVaultColor" | "lastUsed"
	>,
) {
	return deriveDashboardVaults(
		deriveRuntimeItemsView(UNLOCKED, {
			state: "ready",
			value: {
				accountId: "account-1",
				replicaRevision: "1",
				nextVaultColor: "teal",
				lastUsed: { items: {}, vaults: {} },
				...projection,
			},
		}),
	).map(({ vault, itemCount }) => ({ id: vault.id, itemCount }));
}

describe("the Dashboard's Vault list", () => {
	test("each Vault counts its own Items outside the Trash, empty ones included", () => {
		expect(
			vaults({
				vaults: [
					vault("personal-1"),
					vault("team-1", "team"),
					vault("empty-1"),
				],
				items: [
					item("a", "personal-1"),
					item("b", "team-1"),
					item("c", "team-1"),
					item("d", "team-1", "2026-09-25T12:00:00Z"),
				],
			}),
		).toEqual([
			{ id: "personal-1", itemCount: 1 },
			{ id: "team-1", itemCount: 2 },
			{ id: "empty-1", itemCount: 0 },
		]);
	});

	test("an Item whose Vault is not in the view is counted in no Vault", () => {
		expect(
			vaults({ vaults: [vault("vault-1")], items: [item("a", "elsewhere")] }),
		).toEqual([{ id: "vault-1", itemCount: 0 }]);
	});

	test("a view that is not ready lists no Vaults", () => {
		expect(
			deriveDashboardVaults(
				deriveRuntimeItemsView(
					{ ...UNLOCKED, state: "locked" } as RuntimeSessionSnapshot,
					{ state: "idle" },
				),
			),
		).toEqual([]);
	});
});

describe("the Dashboard's Team indicator", () => {
	test("an identity that names a Team counts one Team", () => {
		expect(dashboardTeamCount({ teamName: "Runtime Team" })).toBe(1);
	});

	test("no Team, or no identity yet, counts none", () => {
		expect(dashboardTeamCount({ teamName: null })).toBe(0);
		expect(dashboardTeamCount(null)).toBe(0);
		expect(dashboardTeamCount(undefined)).toBe(0);
	});
});
