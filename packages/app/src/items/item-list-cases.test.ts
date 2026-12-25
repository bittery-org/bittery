import { expect, test } from "bun:test";
import type { RuntimeVaultOption } from "@bittery/client-runtime/presentation";
import cases from "../../../client-runtime/item-list-cases.json";
import { ItemSearch, lookFor } from "../search/find-items";
import { sortedVaults } from "../vaults/vault-look";
import { arrange, type Sorting } from "./arrange";
import { ItemNames } from "./item-names";
import type { Item } from "./items-provider";
import { rankTags } from "./tags";
import { timeWord } from "./time-word";

// Core reads the same list, so that a phone and the Web show the same.
const { expected } = cases;
const now = new Date(cases.now);
/** Core notes the use of an Item for its Vault too. */
const lastUseIn = (vaultId: string) =>
	cases.items
		.flatMap((item) =>
			item.vaultId === vaultId && item.usedAt ? [item.usedAt] : [],
		)
		.sort()
		.at(-1) ?? null;
const vaults = sortedVaults(
	cases.vaults.map(
		({ vaultId, vaultType, name, icon = null, shortForm = null }) =>
			({
				id: vaultId,
				type: vaultType,
				name,
				icon,
				shortForm,
				lastUsedAt: lastUseIn(vaultId),
			}) as RuntimeVaultOption,
	),
);
const all = cases.items.map(
	({ itemId, category, data, usedAt = null, ...item }) =>
		({
			tags: [],
			...data,
			...item,
			id: itemId,
			category: category === "authenticator" ? "totp" : category,
			lastUsedAt: usedAt,
		}) as unknown as Item,
);
const items = all.filter(({ deletedAt }) => !deletedAt);
const trashedItems = all.filter(({ deletedAt }) => deletedAt);
const ids = (list: readonly Item[]) => list.map(({ id }) => id);

test("the Vaults, the tags and what stands beside a name", () => {
	const names = new ItemNames(items);
	expect(vaults.map(({ id }) => id)).toEqual(expected.vaults);
	expect(rankTags(items)).toEqual(expected.tags);
	expect<object>(
		Object.fromEntries(items.map((item) => [item.id, names.detail(item)])),
	).toEqual(expected.details);
});

for (const wanted of expected.lists)
	test(`the list by ${wanted.sorting} ${wanted.vaultId ?? ""}`, () => {
		const { groups, usedVaults } = arrange(
			items.filter(
				({ vaultId }) => !wanted.vaultId || vaultId === wanted.vaultId,
			),
			{
				sorting: wanted.sorting as Sorting,
				vaultIds: vaults.map(({ id }) => id),
				usedAt: ({ lastUsedAt }) => lastUsedAt,
				changedAt: ({ updatedAt }) => updatedAt,
				timeWord: (moment) => timeWord(moment, now),
				neverWord: "Never used here",
			},
		);
		expect<unknown>(
			groups.map((group) => [group.key, ids(group.items)]),
		).toEqual(wanted.sections);
		expect(usedVaults).toBe(wanted.usedVaults ?? 0);
	});

const search = new ItemSearch(items, {
	usedAt: ({ lastUsedAt }) => lastUsedAt,
	vaultName: ({ vaultId }) =>
		vaults.find(({ id }) => id === vaultId)?.name ?? "",
});
const places = { sortedVaults: vaults, tags: rankTags(items), trashedItems };
for (const wanted of expected.searches)
	test(`a search for "${wanted.query}"`, () => {
		const found = lookFor(wanted.query, search, places);
		const [first] = found.hits;
		const { query, hits, ...more } = wanted;
		expect<object>({
			hits: ids(found.hits.map(({ item }) => item)),
			reason: first && search.reasonOf(first, found.marked),
			vaults: found.vaults.map(({ vault }) => vault.id),
			tags: found.tags,
			deleted: ids(found.deleted),
			isPlaceMeant: found.isPlaceMeant,
			near: ids(found.near),
		}).toEqual({
			hits,
			reason: undefined,
			vaults: [],
			tags: [],
			deleted: [],
			isPlaceMeant: false,
			near: [],
			...more,
		});
	});
