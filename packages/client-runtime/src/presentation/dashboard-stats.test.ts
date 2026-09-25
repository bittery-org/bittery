import { describe, expect, test } from "bun:test";
import type { ItemsProjection } from "../../generated/runtime-protocol/contract";
import { LOADING_SESSION, type RuntimeSessionSnapshot } from "../client";
import { deriveDashboardStats } from "./dashboard-stats";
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
		...(deletedAt ? { deletedAt } : {}),
		data: { category: "login", data: { title: itemId } },
	};
}

function vault(vaultId: string, vaultType: "personal" | "team" = "personal") {
	return { vaultId, name: vaultId, vaultType, role: "owner" as const };
}

function stats(
	projection: Omit<ItemsProjection, "accountId" | "replicaRevision">,
) {
	return deriveDashboardStats(
		deriveRuntimeItemsView(UNLOCKED, {
			state: "ready",
			value: { accountId: "account-1", replicaRevision: "1", ...projection },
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
