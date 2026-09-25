import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import {
	ACCEPTED_OWNERS,
	buildInventory,
	findSites,
	stripComments,
	topLevelDeclarations,
} from "./web-legacy-caller-inventory.mjs";

const repoRoot = path.resolve(
	path.dirname(fileURLToPath(import.meta.url)),
	"..",
);

function writeTree(root, files) {
	for (const [file, content] of Object.entries(files)) {
		const target = path.join(root, file);
		mkdirSync(path.dirname(target), { recursive: true });
		writeFileSync(target, content);
	}
}

test("finds legacy sites, ignoring comments and injected callbacks", () => {
	const sites = findSites(
		stripComments(`
			// const ignored = useApiClient(); ignored.teams.update();
			const api = useApiClient();
			api.share.public(token);
			api.teams
				.current()
				.then(() => undefined);
			const ceremony = useMemo(() => createApiClientForServer(url), [url]);
			ceremony.auth.signUp(input);
			this.getClientForAccount(accountId);
			useQuery(apiQueries.auth.registrationStatus(api));
			await core.vaults.deleteVault(id, accountId);
		`),
	);
	const byLabel = new Map(sites.map((site) => [site.label, site]));
	assert.deepEqual([...byLabel.keys()].sort(), [
		"VaultService.deleteVault (stored legacy token)",
		"apiQueries.auth.registrationStatus",
		"createApiClientForServer() as ceremony: auth.signUp",
		"useApiClient() as api: share.public, teams.current",
	]);
	assert.equal(
		byLabel.get("useApiClient() as api: share.public, teams.current")
			.authenticated,
		true,
	);
	assert.equal(
		byLabel.get("createApiClientForServer() as ceremony: auth.signUp")
			.authenticated,
		false,
	);
	assert.equal(
		byLabel.get("apiQueries.auth.registrationStatus").authenticated,
		false,
	);
});

test("an app client calling only public operations is public; a /public accept is not", () => {
	const [publicSite] = findSites(
		"const api = useApiClient(); api.share.public(t);",
	);
	assert.equal(publicSite.authenticated, false);
	// The Server's `/public/team-invitations/{token}/accept` handler requires a Session.
	const [acceptSite] = findSites(
		"const api = useApiClient(); api.teams.invitations.acceptPublic(t);",
	);
	assert.equal(acceptSite.authenticated, true);
});

test("slices a module into top-level declarations", () => {
	const declarations = topLevelDeclarations(
		stripComments(`
			import { a } from "./a";
			export function clean() {
				return "}";
			}
			export async function legacy() {
				const client = createAccountApiClient(token);
				return client.vaults.list();
			}
			export const { first, second: renamed } = build();
		`).replace(/^\t\t\t/gm, ""),
	);
	assert.deepEqual([...declarations.keys()].sort(), [
		"clean",
		"first",
		"legacy",
		"renamed",
	]);
	assert.equal(findSites(declarations.get("clean").text).length, 0);
	assert.equal(findSites(declarations.get("legacy").text).length, 1);
});

test("follows named imports through barrels and classifies callers", () => {
	const root = mkdtempSync(path.join(tmpdir(), "web-legacy-inventory-"));
	try {
		writeTree(root, {
			"packages/lib/package.json": JSON.stringify({
				name: "@bittery/lib",
				exports: { "./hooks": "./src/hooks/index.ts" },
			}),
			"packages/lib/src/hooks/index.ts": [
				'export { useLegacy, type LegacyInput } from "./use-legacy";',
				'export { useClean } from "./use-clean";',
				'export * from "./star";',
			].join("\n"),
			"packages/lib/src/hooks/use-legacy.ts": [
				'import { useApiClient } from "@bittery/shared/api";',
				"export interface LegacyInput { id: string }",
				"export function useLegacy() {",
				"\tconst api = useApiClient();",
				'\treturn () => api.teams.update("team");',
				"}",
			].join("\n"),
			"packages/lib/src/hooks/use-clean.ts": [
				'import { cleanHelper } from "../service";',
				"export function useClean() {",
				"\treturn cleanHelper();",
				"}",
			].join("\n"),
			"packages/lib/src/hooks/star.ts": [
				'import { legacyHelper } from "../service";',
				"export function useStarred() {",
				"\treturn legacyHelper();",
				"}",
			].join("\n"),
			"packages/lib/src/service.ts": [
				"export function cleanHelper() {",
				"\treturn 1;",
				"}",
				"export async function legacyHelper() {",
				"\tconst client = await createStoredAccountApiClient(storage, id);",
				"\treturn client?.vaults.list();",
				"}",
			].join("\n"),
			"apps/web/src/clean.tsx":
				'import { useClean } from "@bittery/lib/hooks";\nexport const A = () => useClean();\n',
			"apps/web/src/types-only.tsx":
				'import type { LegacyInput } from "@bittery/lib/hooks";\nexport type B = LegacyInput;\n',
			"apps/web/src/owned.tsx":
				'import { useLegacy } from "@bittery/lib/hooks";\nexport const C = () => useLegacy();\n',
			"apps/web/src/starred.tsx":
				'import { useStarred } from "@bittery/lib/hooks";\nexport const D = () => useStarred();\n',
			"apps/web/src/share.tsx":
				"const api = useApiClient();\nexport const E = (t) => api.share.public(t);\n",
			"apps/web/src/screen.tsx":
				'import { C } from "@/owned";\nexport const F = () => C();\n',
			"apps/web/src/formerly-owned.tsx":
				"const api = useApiClient();\nexport const G = (t) => api.share.public(t);\n",
		});
		const inventory = buildInventory({
			repoRoot: root,
			owners: new Map([
				["apps/web/src/owned.tsx", "107"],
				// Moved to the Runtime: the entry must go, not linger.
				["apps/web/src/clean.tsx", "117"],
				// Left with public sites only once its authenticated call moved: also stale.
				["apps/web/src/formerly-owned.tsx", "119"],
			]),
		});
		const byCaller = new Map(
			inventory.callers.map((entry) => [entry.caller, entry]),
		);
		assert.deepEqual(
			[...byCaller.keys()],
			[
				"apps/web/src/formerly-owned.tsx",
				"apps/web/src/owned.tsx",
				"apps/web/src/share.tsx",
				"apps/web/src/starred.tsx",
			],
		);
		assert.equal(byCaller.get("apps/web/src/owned.tsx").owner, "107");
		assert.deepEqual(byCaller.get("apps/web/src/owned.tsx").importers, [
			"apps/web/src/screen.tsx",
		]);
		assert.equal(
			byCaller.get("apps/web/src/owned.tsx").sites[0].module,
			"packages/lib/src/hooks/use-legacy.ts",
		);
		assert.equal(byCaller.get("apps/web/src/share.tsx").owner, "public");
		assert.equal(byCaller.get("apps/web/src/starred.tsx").owner, "unowned");
		assert.deepEqual(inventory.unowned, ["apps/web/src/starred.tsx"]);
		assert.deepEqual(inventory.stale, [
			"apps/web/src/clean.tsx",
			"apps/web/src/formerly-owned.tsx",
		]);
	} finally {
		rmSync(root, { recursive: true, force: true });
	}
});

test("every authenticated Web legacy caller has an accepted owner", () => {
	const inventory = buildInventory({ repoRoot });
	// A new unowned caller needs an owner decision (a ticket in `OWNERS`); do not add an
	// exception here to make the test pass.
	assert.deepEqual(inventory.unowned, []);
	// A caller that moved to the Runtime leaves `OWNERS` with it.
	assert.deepEqual(inventory.stale, []);
	assert.deepEqual(inventory.misowned, []);
	for (const entry of inventory.callers) {
		if (entry.owner === "public") assert.equal(entry.authenticated, false);
		else if (entry.owner !== "unowned")
			assert.ok(ACCEPTED_OWNERS.has(entry.owner), entry.caller);
	}
	const owners = new Map(
		inventory.callers.map((entry) => [entry.caller, entry.owner]),
	);
	assert.equal(
		owners.get("apps/web/src/components/teams/team-settings.tsx"),
		"117",
	);
	assert.equal(owners.get("apps/web/src/router.tsx"), "wiring");
	assert.equal(owners.get("apps/web/src/routes/_app/vaults/route.tsx"), "118");
	assert.equal(
		owners.get("apps/web/src/routes/_app/vaults/$vaultId/index.tsx"),
		"118",
	);
	assert.equal(
		owners.get("apps/web/src/routes/_auth/invite.$token.tsx"),
		"119",
	);
	assert.equal(
		owners.get("apps/web/src/providers/account-runtime-provider.tsx"),
		"120",
	);
	// Runtime-owned screens from 110–113 reach no legacy client.
	for (const caller of [
		"apps/web/src/components/dashboard/vaults-card.tsx",
		"apps/web/src/components/dashboard/devices-card.tsx",
		"apps/web/src/components/settings/device-management.tsx",
		"apps/web/src/routes/_app/billing.tsx",
		"apps/web/src/routes/_app/admin/index.tsx",
		"apps/web/src/routes/_app/home.tsx",
		"apps/web/src/components/layout/sidebar.tsx",
	]) {
		assert.equal(owners.has(caller), false, caller);
	}
});
