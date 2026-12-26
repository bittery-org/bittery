import { describe, expect, test } from "bun:test";
import { readdirSync, readFileSync } from "node:fs";
import type { ItemCategory } from "@bittery/api-contract";
import type { DecryptedItemData } from "@bittery/types/item-data";
import type { ItemsProjection } from "../../generated/runtime-protocol/contract";
import { LOADING_SESSION, type RuntimeSessionSnapshot } from "../client";
import {
	creatableVaults,
	deriveRuntimeItemsView,
	findRuntimeVault,
	mapRuntimeItemsProjection,
	mapRuntimeVaults,
	toRuntimeItemDraft,
} from "./items";

function session(
	partial: Partial<RuntimeSessionSnapshot>,
): RuntimeSessionSnapshot {
	return { ...LOADING_SESSION, ...partial } as RuntimeSessionSnapshot;
}

const PERSONAL_VAULT = {
	vaultId: "vault-1",
	name: "Personal",
	vaultType: "personal" as const,
	role: "owner" as const,
	keyRotationDue: false,
	members: [],
	color: "teal" as const,
};

const ONE_ITEM: ItemsProjection = {
	nextVaultColor: "teal",
	lastUsed: { items: {}, vaults: {} },
	accountId: "account-1",
	replicaRevision: "4",
	vaults: [PERSONAL_VAULT],
	items: [
		{
			itemId: "item-1",
			accountId: "account-1",
			vaultId: "vault-1",
			status: "authoritative",
			favorite: false,
			createdAt: "2026-08-23T00:00:00Z",
			updatedAt: "2026-08-23T00:00:00Z",
			changedBy: { type: "you" as const },
			data: {
				category: "login",
				data: {
					title: "Bank",
				},
			},
		},
	],
};

describe("what stands in which list", () => {
	const [saved] = ONE_ITEM.items;
	const refused = {
		...saved,
		itemId: "operation-1",
		status: "failed" as const,
		unsaved: {
			operationId: "operation-1",
			rejectionCode: "item_version_conflict",
		},
	} as ItemsProjection["items"][number];
	const change = {
		operationId: "operation-1",
		kind: "updateItem" as const,
		vaultId: "vault-1",
		acceptedAt: "2026-08-23T00:00:00Z",
		rejectionCode: "item_version_conflict",
		hasContent: true,
		items: [{ itemId: "item-1", title: "Bank" }],
		isQuestion: false,
	};
	const unlocked = session({ state: "unlocked", accountId: "account-1" });
	const view = (value: ItemsProjection) =>
		deriveRuntimeItemsView(unlocked, { state: "ready", value });
	const ids = (items: { id: string }[]) => items.map(({ id }) => id);

	test("a change that was refused is in the list, but counts as no Item", () => {
		const shown = view({
			...ONE_ITEM,
			items: [...ONE_ITEM.items, refused],
			unsaved: [change],
		});
		expect(ids(shown.listedItems)).toEqual(["item-1", "operation-1"]);
		expect(ids(shown.items)).toEqual(["item-1"]);
		expect(shown.unsaved).toEqual([change]);
	});

	test("it stays in the list if the person had also put the Item in the trash", () => {
		const shown = view({
			...ONE_ITEM,
			items: [{ ...refused, deletedAt: "2026-08-24T00:00:00Z" }],
		});
		expect(ids(shown.listedItems)).toEqual(["operation-1"]);
		expect(shown.trashedItems).toEqual([]);
	});

	test("a former Member comes with the Items to change", () => {
		const other = {
			...saved,
			itemId: "item-2",
		} as ItemsProjection["items"][number];
		const [paula] = view({
			...ONE_ITEM,
			items: [...ONE_ITEM.items, other],
			formerMembers: [
				{
					userId: "paula",
					name: "Paula",
					vaults: [{ vaultId: "vault-1", endedAt: "2026-08-24T00:00:00Z" }],
					passwords: [
						{ itemId: "item-1" },
						{ itemId: "item-2", sameAs: "item-1" },
					],
					handled: 3,
				},
			],
		}).formerMembers;
		expect(paula).toMatchObject({ name: "Paula", handled: 3 });
		expect(
			paula?.passwords.map(({ item, sameAs }) => [item.id, sameAs?.id]),
		).toEqual([
			["item-1", undefined],
			["item-2", "item-1"],
		]);
	});

	test("an Item that does not open is named", () => {
		const unreadable = [{ itemId: "item-2", vaultId: "vault-1" }];
		expect(view({ ...ONE_ITEM, unreadable }).unreadable).toEqual(unreadable);
	});

	test("a locked Account shows none of it", () => {
		const locked = deriveRuntimeItemsView(session({ state: "locked" }), {
			state: "ready",
			value: { ...ONE_ITEM, items: [refused], unsaved: [change] },
		});
		expect(locked.listedItems).toEqual([]);
		expect(locked.unsaved).toEqual([]);
	});
});

describe("Runtime Items projection mapping", () => {
	test("preserves Runtime order and does not filter or sort", () => {
		const mapped = mapRuntimeItemsProjection({
			accountId: "account-1",
			replicaRevision: "4",
			nextVaultColor: "teal" as const,
			lastUsed: { items: {}, vaults: {} },
			vaults: [],
			items: [
				{
					itemId: "item-b",
					accountId: "account-1",
					vaultId: "vault-1",
					status: "authoritative",
					favorite: true,
					createdAt: "2026-08-23T00:00:00Z",
					updatedAt: "2026-08-23T01:00:00Z",
					changedBy: { type: "you" as const },
					data: {
						category: "login",
						data: {
							title: "Beta",
						},
					},
				},
				{
					itemId: "item-a",
					accountId: "account-1",
					vaultId: "vault-1",
					status: "authoritative",
					favorite: false,
					createdAt: "2026-08-23T00:00:00Z",
					updatedAt: "2026-08-23T00:00:00Z",
					changedBy: { type: "you" as const },
					data: {
						category: "login",
						data: {
							title: "Alpha",
						},
					},
				},
			],
		});
		expect(mapped.map((item) => item.id)).toEqual(["item-b", "item-a"]);
		expect(mapped.map((item) => item.title)).toEqual(["Beta", "Alpha"]);
		expect(mapped[0]?.favorite).toBe(true);
		expect(mapped[1]?.favorite).toBe(false);
		expect(mapped[0]?.createdAt).toBe("2026-08-23T00:00:00Z");
		expect(mapped[0]?.updatedAt).toBe("2026-08-23T01:00:00Z");
	});

	test("carries the whole Login Item, custom fields included", () => {
		const [mapped] = mapRuntimeItemsProjection({
			accountId: "account-1",
			replicaRevision: "4",
			nextVaultColor: "teal" as const,
			lastUsed: { items: {}, vaults: {} },
			vaults: [],
			items: [
				{
					itemId: "item-1",
					accountId: "account-1",
					vaultId: "vault-1",
					status: "authoritative",
					favorite: false,
					createdAt: "2026-08-23T00:00:00Z",
					updatedAt: "2026-08-23T00:00:00Z",
					changedBy: { type: "you" as const },
					data: {
						category: "login",
						data: {
							title: "Bank",
							username: "person",
							password: "secret",
							url: "https://bank.test",
							urls: ["https://bank.test"],
							notes: "note",
							tags: ["finance"],
							customFields: [
								{
									id: "field-1",
									label: "PIN",
									value: "1234",
									type: "password",
								},
							],
						},
					},
				},
			],
		});
		expect(mapped?.username).toBe("person");
		expect(mapped?.password).toBe("secret");
		expect(mapped?.url).toBe("https://bank.test");
		expect(mapped?.tags).toEqual(["finance"]);
		expect(mapped?.customFields).toEqual([
			{ id: "field-1", label: "PIN", value: "1234", type: "password" },
		]);
	});

	test("turns an absent optional field into undefined, not null", () => {
		const [mapped] = mapRuntimeItemsProjection({
			accountId: "account-1",
			replicaRevision: "4",
			nextVaultColor: "teal" as const,
			lastUsed: { items: {}, vaults: {} },
			vaults: [],
			items: [
				{
					itemId: "item-1",
					accountId: "account-1",
					vaultId: "vault-1",
					status: "pending",
					favorite: false,
					createdAt: "2026-08-23T00:00:00Z",
					updatedAt: "2026-08-23T00:00:00Z",
					changedBy: { type: "you" as const },
					data: {
						category: "login",
						data: {
							title: "Bank",
							url: null,
							username: null,
							password: null,
							notes: null,
							note: null,
						},
					},
				},
			],
		});
		expect(mapped?.url).toBeUndefined();
		expect(mapped?.username).toBeUndefined();
		expect(mapped?.password).toBeUndefined();
		expect(mapped?.notes).toBeUndefined();
		expect(mapped?.note).toBeUndefined();
		expect(mapped?.urls).toEqual([]);
		expect(mapped?.tags).toEqual([]);
		expect(mapped?.customFields).toBeUndefined();
	});

	test("keeps deleted and Attachment authority in the Runtime-backed host shape", () => {
		const [mapped] = mapRuntimeItemsProjection({
			...ONE_ITEM,
			items: [
				{
					...ONE_ITEM.items[0]!,
					deletedAt: "2026-08-30T12:00:00Z",
					attachments: [
						{
							accountId: "account-1",
							attachmentId: "attachment-1",
							itemId: "item-1",
							vaultId: "vault-1",
							name: "report.txt",
							contentType: "text/plain",
							fileSize: 42,
							uploadedBy: "user-1",
							createdAt: "2026-08-30T11:00:00Z",
						},
					],
				},
			],
		});

		expect(mapped?.deletedAt).toBe("2026-08-30T12:00:00Z");
		expect(mapped?.attachments).toEqual([
			{
				id: "attachment-1",
				accountId: "account-1",
				itemId: "item-1",
				vaultId: "vault-1",
				name: "report.txt",
				contentType: "text/plain",
				fileSize: 42,
				uploadedBy: "user-1",
				createdAt: "2026-08-30T11:00:00Z",
			},
		]);
	});

	test("an Item carries its Vault, so no page needs a second source", () => {
		const [mapped] = mapRuntimeItemsProjection({
			...ONE_ITEM,
			vaults: [
				{
					vaultId: "vault-1",
					name: "Personal",
					vaultType: "personal",
					icon: "lock",
					imageUrl: "https://images.test/vault.png",
					role: "owner",
					keyRotationDue: false,
					members: [],
					color: "teal" as const,
				},
			],
		});
		expect(mapped?.vault).toEqual({
			id: "vault-1",
			name: "Personal",
			type: "personal",
			shortForm: null,
			color: "teal",
			icon: "lock",
			imageUrl: "https://images.test/vault.png",
		});
	});

	test("an Item whose Vault the projection omits is named, not invented", () => {
		const [mapped] = mapRuntimeItemsProjection({ ...ONE_ITEM, vaults: [] });
		expect(mapped?.vault.id).toBe("vault-1");
		expect(mapped?.vault.name).toBe("");
	});
});

describe("what the vault pages render", () => {
	test("trash leaves ordinary lists, counts and tags while remaining available for restore", () => {
		const trashed = {
			...ONE_ITEM.items[0]!,
			deletedAt: "2026-08-30T12:00:00Z",
			favorite: true,
			data: {
				category: "login" as const,
				data: { title: "Trashed", tags: ["only-trash"] },
			},
		};
		const view = deriveRuntimeItemsView(
			session({ state: "unlocked", accountId: "account-1" }),
			{
				state: "ready",
				value: {
					...ONE_ITEM,
					items: [trashed, { ...ONE_ITEM.items[0]!, itemId: "active" }],
				},
			},
		);
		expect(view.items.map((item) => item.id)).toEqual(["active"]);
		expect(view.items.filter((item) => item.favorite)).toEqual([]);
		expect(view.items.flatMap((item) => item.tags ?? [])).toEqual([]);
		expect(view.trashedItems.map((item) => item.id)).toEqual(["item-1"]);
		const restored = deriveRuntimeItemsView(
			session({ state: "unlocked", accountId: "account-1" }),
			{ state: "ready", value: ONE_ITEM },
		);
		expect(restored.items.map((item) => item.id)).toEqual(["item-1"]);
		expect(restored.trashedItems).toEqual([]);
	});
	test("a restored but locked Account is a lock, not an empty list", () => {
		const view = deriveRuntimeItemsView(
			session({ state: "locked", accountId: "account-1" }),
			{ state: "idle" },
		);
		expect(view.state).toBe("locked");
		expect(view.items).toEqual([]);
	});

	test("an Account that locks underneath an open observation is a lock", () => {
		const view = deriveRuntimeItemsView(
			session({ state: "unlocked", accountId: "account-1" }),
			{ state: "failed", code: "AUTHENTICATION_REQUIRED" },
		);
		expect(view.state).toBe("locked");
		expect(view.code).toBe("AUTHENTICATION_REQUIRED");
	});

	test("an unlocked Account with no Items is ready and empty, not locked", () => {
		const view = deriveRuntimeItemsView(
			session({ state: "unlocked", accountId: "account-1" }),
			{
				state: "ready",
				value: { ...ONE_ITEM, items: [] },
			},
		);
		expect(view.state).toBe("ready");
		expect(view.items).toEqual([]);
	});

	test("an unlocked Account with Items maps them", () => {
		const view = deriveRuntimeItemsView(
			session({ state: "unlocked", accountId: "account-1" }),
			{ state: "ready", value: ONE_ITEM },
		);
		expect(view.state).toBe("ready");
		expect(view.items.map((item) => item.id)).toEqual(["item-1"]);
	});

	test("still loading is not the same answer as empty", () => {
		expect(
			deriveRuntimeItemsView(session({ state: "loading" }), { state: "idle" })
				.state,
		).toBe("loading");
		expect(
			deriveRuntimeItemsView(
				session({ state: "unlocked", accountId: "account-1" }),
				{ state: "loading" },
			).state,
		).toBe("loading");
	});

	test("a broken observation says so instead of showing an empty vault", () => {
		const view = deriveRuntimeItemsView(
			session({ state: "unlocked", accountId: "account-1" }),
			{ state: "failed", code: "INVARIANT_VIOLATION" },
		);
		expect(view.state).toBe("unavailable");
		expect(view.code).toBe("INVARIANT_VIOLATION");
	});

	test("a signed-out Device is signed out, not empty", () => {
		expect(
			deriveRuntimeItemsView(session({ state: "signedOut" }), { state: "idle" })
				.state,
		).toBe("signedOut");
	});
});

describe("what an unfinished write looks like to the list", () => {
	function projection(
		status: "pending" | "authoritative" | "failed",
	): ItemsProjection {
		return {
			accountId: "account-1",
			replicaRevision: "4",
			nextVaultColor: "teal" as const,
			lastUsed: { items: {}, vaults: {} },
			vaults: [],
			items: [
				{
					itemId: "item-1",
					accountId: "account-1",
					vaultId: "vault-1",
					status,
					favorite: false,
					createdAt: "2026-08-23T00:00:00Z",
					updatedAt: "2026-08-23T00:00:00Z",
					changedBy: { type: "you" as const },
					data: {
						category: "login",
						data: {
							title: "Bank",
						},
					},
				},
			],
		};
	}

	test("an offline create arrives as pending, not as a saved Item", () => {
		const [mapped] = mapRuntimeItemsProjection(projection("pending"));
		expect(mapped?.runtimeStatus).toBe("pending");
	});

	test("a rejected Operation arrives as failed, not as a saved Item", () => {
		const [mapped] = mapRuntimeItemsProjection(projection("failed"));
		expect(mapped?.runtimeStatus).toBe("failed");
	});

	test("an authoritative Item says so", () => {
		const [mapped] = mapRuntimeItemsProjection(projection("authoritative"));
		expect(mapped?.runtimeStatus).toBe("authoritative");
	});
});

describe("the Vaults a create can use", () => {
	const VAULTS = [
		{
			vaultId: "personal-1",
			name: "Personal",
			vaultType: "personal" as const,
			role: "owner" as const,
			keyRotationDue: true,
			members: [],
			color: "teal" as const,
		},
		{
			vaultId: "readonly-1",
			name: "Shared with me",
			vaultType: "personal" as const,
			role: "read-only" as const,
			keyRotationDue: true,
			members: [],
			color: "teal" as const,
		},
		{
			vaultId: "team-1",
			name: "Team",
			vaultType: "team" as const,
			role: "member" as const,
			keyRotationDue: true,
			members: [],
			color: "teal" as const,
		},
	];

	test("the Runtime names them", () => {
		const view = deriveRuntimeItemsView(
			session({ state: "unlocked", accountId: "account-1" }),
			{
				state: "ready",
				value: { ...ONE_ITEM, vaults: VAULTS },
			},
		);
		expect(view.vaults.map((vault) => vault.id)).toEqual([
			"personal-1",
			"readonly-1",
			"team-1",
		]);
		expect(view.vaults[0]?.name).toBe("Personal");
		expect(view.vaults[0]?.role).toBe("owner");
		expect(view.vaults[0]?.writable).toBe(true);
		expect(view.vaults[1]?.role).toBe("read-only");
		expect(view.vaults[1]?.writable).toBe(false);
	});

	test("a Vault carries the Account it belongs to, as the Runtime names it", () => {
		const vaults = mapRuntimeVaults({ ...ONE_ITEM, vaults: VAULTS });
		expect(vaults.every((vault) => vault.accountId === "account-1")).toBe(true);
	});

	test("every writable Vault is offered as a create target", () => {
		expect(
			creatableVaults(mapRuntimeVaults({ ...ONE_ITEM, vaults: VAULTS })).map(
				(v) => v.id,
			),
		).toEqual(["personal-1", "team-1"]);
	});

	test("an Account with no Vaults offers none instead of guessing", () => {
		expect(
			creatableVaults(mapRuntimeVaults({ ...ONE_ITEM, vaults: [] })),
		).toEqual([]);
	});

	test("a page that needs one Vault finds it, and says so when it cannot", () => {
		const vaults = mapRuntimeVaults({ ...ONE_ITEM, vaults: VAULTS });
		expect(findRuntimeVault(vaults, "team-1")?.name).toBe("Team");
		expect(findRuntimeVault(vaults, "missing-1")).toBeNull();
	});

	test("a key that Bittery could not check is confirmed before it is replaced", () => {
		const unconfirmed = VAULTS.map((vault) => ({
			...vault,
			unconfirmedKeyId: "key-2",
		}));
		const vaults = mapRuntimeVaults({ ...ONE_ITEM, vaults: unconfirmed });
		expect(vaults.map((vault) => vault.unconfirmedKeyId)).toEqual([
			"key-2",
			// Somebody who only reads saves nothing under it.
			null,
			"key-2",
		]);
		expect(vaults.some((vault) => vault.needsNewKey)).toBe(false);
		expect(vaults.some((vault) => vault.isKeyNotMadeByYou)).toBe(false);
		const [own] = mapRuntimeVaults({
			...ONE_ITEM,
			vaults: unconfirmed.map((vault) => ({
				...vault,
				unconfirmedKeyReason: "notMadeByYou" as const,
			})),
		});
		expect(own?.isKeyNotMadeByYou).toBe(true);
	});

	test("a Vault says who may write and whether it needs a new key", () => {
		expect(
			mapRuntimeVaults({ ...ONE_ITEM, vaults: VAULTS }).map(
				({ id, name, type, role, needsNewKey }) =>
					[id, name, type, role, needsNewKey] as const,
			),
		).toEqual([
			["personal-1", "Personal", "personal", "owner", true],
			["readonly-1", "Shared with me", "personal", "read-only", false],
			["team-1", "Team", "team", "member", false],
		]);
	});
});

describe("the draft the Runtime is asked to seal", () => {
	test("ordinary Login creation strips empty credential metadata and rejects private credentials", () => {
		expect(
			toRuntimeItemDraft("login", { title: "Login", passkeys: [] }),
		).toEqual({
			category: "login",
			data: { title: "Login" },
		});
		expect(() =>
			toRuntimeItemDraft("login", {
				title: "Login",
				passkeys: [{ privateKey: "injected" } as never],
			}),
		).toThrow();
	});
	test("preserves all categories and extended fields at creation", () => {
		const drafts: Array<{ category: ItemCategory; data: DecryptedItemData }> = [
			{
				category: "login",
				data: {
					title: "Login",
					totpSecret: "JBSWY3DPEHPK3PXP",
				},
			},
			{ category: "secure-note", data: { title: "Note", note: "body" } },
			{
				category: "credit-card",
				data: { title: "Card", cardNumber: "4111111111111111" },
			},
			{
				category: "identity",
				data: {
					title: "Identity",
					firstName: "Person",
					passportNumber: "1234",
				},
			},
			{
				category: "totp",
				data: {
					title: "Authenticator",
					totpSecret: "JBSWY3DPEHPK3PXP",
					linkedItemId: "login-1",
				},
			},
		];
		for (const item of drafts) {
			expect<unknown>(
				toRuntimeItemDraft(item.category, { ...item.data }),
			).toEqual({
				category: item.category === "totp" ? "authenticator" : item.category,
				data: item.data,
			});
		}
	});
});

test("Import projections retain each category and every category-specific field", () => {
	const drafts: ItemsProjection["items"][number]["data"][] = [
		{
			category: "login",
			data: {
				title: "Login",
				passwordHistory: [{ password: "old", changedAt: "2026-09-01" }],
				totpSecret: "secret",
			},
		},
		{ category: "secure-note", data: { title: "Note", note: "body" } },
		{
			category: "credit-card",
			data: { title: "Card", cardNumber: "1234", cvv: "567" },
		},
		{
			category: "identity",
			data: { title: "Identity", firstName: "Pat", email: "pat@example.test" },
		},
		{
			category: "authenticator",
			data: { title: "Authenticator", totpSecret: "secret", totpDigits: 8 },
		},
	];
	const item = ONE_ITEM.items[0];
	if (!item) throw new Error("Item fixture is missing");
	const mapped = mapRuntimeItemsProjection({
		...ONE_ITEM,
		items: drafts.map((data, index) => ({
			...item,
			itemId: `import-${index}`,
			data,
			favorite: true,
		})),
	});
	expect(mapped.map((item) => item.category)).toEqual([
		"login",
		"secure-note",
		"credit-card",
		"identity",
		"totp",
	]);
	for (const [index, draft] of drafts.entries())
		expect(mapped[index]).toMatchObject({ ...draft.data, favorite: true });
});

test("the presentation entrypoint imports no React", () => {
	for (const name of readdirSync(new URL(".", import.meta.url))) {
		if (name.includes(".test.")) continue;
		const source = readFileSync(new URL(name, import.meta.url), "utf8");
		expect(source).not.toMatch(/from "(?:react|react-dom)(?:\/[^"]*)?"/);
		expect(source).not.toContain("@tanstack/react");
	}
});
