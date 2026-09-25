import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";

/**
 * Every page that renders a list of Items.
 *
 * These assertions say what each page *does* read. What no page may read is not checked
 * here any more: `scripts/transitional-reachability.test.ts` audits the whole Web entry
 * graph for that, because the file list this used to grep reported the migration complete
 * while three consumers outside it were still on `useItems`.
 */
const ITEM_LIST_PAGES = [
	"../routes/_app/vaults/index.tsx",
	"../routes/_app/vaults/favorites.tsx",
	"../routes/_app/vaults/tag.$tagName.tsx",
	"../routes/_app/vaults/$vaultId/index.tsx",
	"../routes/_app/vaults/route.tsx",
	"../routes/_app/security.lazy.tsx",
	"../components/dashboard/recent-activity-card.tsx",
	"../components/dashboard/security-posture-card.tsx",
] as const;

describe("Web pages read the Runtime Items view", () => {
	test("existing ItemList still owns filter and sort", () => {
		const source = readFileSync(
			new URL("../components/vault/item-list.tsx", import.meta.url),
			"utf8",
		);
		expect(source).toContain("useItemListFilters");
		expect(source).toContain("filteredItems");
		expect(source).toContain("sortField");
	});

	test("every page that lists Items reads the Runtime observation", () => {
		for (const relative of ITEM_LIST_PAGES) {
			const source = readFileSync(new URL(relative, import.meta.url), "utf8");
			expect(source).toContain("useRuntimeItemsView");
		}
	});

	test("the Runtime client is built above React, not inside it", () => {
		const composition = readFileSync(
			new URL("./crypto.ts", import.meta.url),
			"utf8",
		);
		expect(composition).toContain("createRuntimeClient");

		const router = readFileSync(
			new URL("../router.tsx", import.meta.url),
			"utf8",
		);
		expect(router).toContain("<RuntimeProvider client={runtimeClient}>");
		expect(router).not.toContain("createRuntimeClient");
	});

	test("the list and the detail pane both read the status", () => {
		for (const relative of [
			"../components/vault/item-list.tsx",
			"../components/vault/item-detail-pane.tsx",
		]) {
			const source = readFileSync(new URL(relative, import.meta.url), "utf8");
			expect(source).toContain("runtimeStatus");
		}
	});
});

describe("where a create goes", () => {
	const CREATE_PAGES = [
		"../routes/_app/vaults/index.tsx",
		"../routes/_app/vaults/favorites.tsx",
		"../routes/_app/vaults/tag.$tagName.tsx",
		"../routes/_app/vaults/$vaultId/index.tsx",
	] as const;
	/** The three pages that offer a create across every Vault the Account holds. */
	const ALL_VAULT_PAGES = CREATE_PAGES.slice(0, 3);

	test("every vault page hands its create to the Runtime", () => {
		for (const relative of CREATE_PAGES) {
			const source = readFileSync(new URL(relative, import.meta.url), "utf8");
			expect(source).toContain("useAcceptItem");
			expect(source).toContain("creatableVaults");
		}
		const hook = readFileSync(
			new URL("../hooks/use-accept-item.ts", import.meta.url),
			"utf8",
		);
		expect(hook).toContain("@bittery/client-runtime/react");
		expect(hook).toContain("runtime.createItem");
		expect(hook).toContain("toRuntimeItemDraft");
		expect(hook).not.toContain("@bittery/core/hooks");
		expect(hook).not.toContain("@bittery/storage");
		expect(hook).not.toContain("@bittery/sync");
	});

	test("the writable Vault comes from the Runtime, so an Item is not read-only", () => {
		for (const relative of ALL_VAULT_PAGES) {
			const source = readFileSync(new URL(relative, import.meta.url), "utf8");
			expect(source).toContain("canWriteVault");
		}
		// The single-Vault page asks the same question of the one Vault it renders.
		const vaultPage = readFileSync(
			new URL("../routes/_app/vaults/$vaultId/index.tsx", import.meta.url),
			"utf8",
		);
		expect(vaultPage).toContain("findRuntimeVault");
		expect(vaultPage).toContain("vault?.writable === true");
	});

	test("the vault sidebar and its counts read the Runtime projection", () => {
		const layout = readFileSync(
			new URL("../routes/_app/vaults/route.tsx", import.meta.url),
			"utf8",
		);
		expect(layout).toContain("vaultNavEntries");
		expect(layout).toContain(
			'useItemCounts(itemsState === "ready" ? items : undefined)',
		);
	});
});
