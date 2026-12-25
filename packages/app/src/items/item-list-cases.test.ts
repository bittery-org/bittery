import { expect, test } from "bun:test";
import type { RuntimeVaultOption } from "@bittery/client-runtime/presentation";
import cases from "../../../client-runtime/item-list-cases.json";
import { ItemSearch, readShortForm } from "../search/find-items";
import { sortedVaults } from "../vaults/vault-look";
import { arrange, type Sorting } from "./arrange";
import { ItemNames } from "./item-names";
import type { Item } from "./items-provider";
import { rankTags } from "./tags";
import { timeWord } from "./time-word";

// Core reads the same list, so that a phone and the Web show the same.
const { expected } = cases;
const now = new Date(cases.now);
const vaults = sortedVaults(
	cases.vaults.map(
		({ vaultId, vaultType, name, icon = null, shortForm = null }) =>
			({
				id: vaultId,
				type: vaultType,
				name,
				icon,
				shortForm,
			}) as RuntimeVaultOption,
	),
);
const items = cases.items
	.filter((item) => !("deletedAt" in item))
	.map(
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
	kindName: () => "",
});
for (const { query, hits, reason, near = [] } of expected.searches)
	test(`a search for "${query}"`, () => {
		const { vaultIds, rest } = readShortForm(query, vaults);
		const inNamed = vaultIds.size > 0 ? search.find(rest, vaultIds) : [];
		const isInNamed = inNamed.length > 0;
		const found = isInNamed ? inNamed : search.find(query);
		expect(ids(found.map(({ item }) => item))).toEqual(hits);
		const [first] = found;
		expect(first && search.reasonOf(first, isInNamed ? rest : query)).toEqual(
			reason,
		);
		expect(found.length > 0 ? [] : ids(search.near(query))).toEqual(near);
	});
