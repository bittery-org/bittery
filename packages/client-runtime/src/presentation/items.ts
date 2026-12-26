import type { ItemCategory, VaultRole } from "@bittery/api-contract";
import type {
	DecryptedItemData,
	ItemContextMetadata,
	PublicDecryptedItemData,
} from "@bittery/types/item-data";
import type {
	EditableItemDraft,
	FormerMember,
	ItemsProjection,
	PublicItemDraft,
	RuntimeErrorCode,
	UnreadableItem,
	UnsavedChange,
	VaultColor,
	VaultMemberProjection,
} from "../../generated/runtime-protocol/contract";
import type { RuntimeSessionSnapshot, RuntimeSnapshot } from "../client";
import type { VaultOption } from "./vault-option";

/** The existing Item presentation shape, derived from the generated projection's mapper. */
export type RuntimeListItem = ReturnType<
	typeof mapRuntimeItemsProjection
>[number] &
	ItemContextMetadata;

/** A Vault the Runtime knows, in the shape the existing item form already reads. */
export type RuntimeVaultOption = VaultOption & {
	/** This Account's membership, in the Server's own closed set. */
	readonly role: VaultRole;
	/** Whether this Device may write Items here. The Vault's role, not the create rule. */
	readonly writable: boolean;
	/** It was made here, and the Server has not confirmed it yet. What goes into it waits as well. */
	readonly isWaiting: boolean;
	/** Somebody lost access, and this Account is an owner or admin who can replace the key. */
	readonly needsNewKey: boolean;
	/**
	 * The new key of the Vault, while Bittery could not check it and this Account wants to write
	 * here. The person has to confirm it first.
	 */
	readonly unconfirmedKeyId: string | null;
	/** That key is not one that this person made, although the Vault belongs to them. */
	readonly isKeyNotMadeByYou: boolean;
	/** When this person used it last on this Device, or `null`. */
	readonly lastUsedAt: string | null;
	/** Everybody who can open it, this person included, in the order they joined. */
	readonly members: readonly VaultMemberProjection[];
	/** The Account the Vault belongs to, as the Runtime names it. */
	readonly accountId: string;
};

const NO_ITEMS: RuntimeListItem[] = [];
const NO_VAULTS: RuntimeVaultOption[] = [];

/**
 * What the vault pages render. A boolean cannot hold this: "still loading", "locked",
 * "signed out", and "empty" all reached the old `isLoading: false` and came out as the
 * empty-vault state, which in a password manager reads as data loss.
 */
export type RuntimeItemsState =
	"loading" | "ready" | "locked" | "signedOut" | "missing" | "unavailable";

export interface RuntimeItemsView {
	/** Active Items for counts, tags and security views. */
	readonly items: RuntimeListItem[];
	/**
	 * What a list of Items shows: the active Items, and each change that the Server refused as an
	 * entry of its own beside the Item it was made to.
	 */
	readonly listedItems: RuntimeListItem[];
	/** Deleted Items remain available only to the Trash presentation. */
	readonly trashedItems: RuntimeListItem[];
	/** Items that exist, but of which this Device can show nothing. */
	readonly unreadable: readonly UnreadableItem[];
	/** Changes that the Server refused, until the person has decided about them. */
	readonly unsaved: readonly UnsavedChange[];
	/** Whether this Device looks for leaked passwords, and when the last answer came. */
	readonly leakCheck: { isOn: boolean; checkedAt: string | null };
	/** The person wants no icons of websites on this Device, so nobody asks the Server for one. */
	readonly hidesWebsiteIcons: boolean;
	/** Who could see passwords that still count. The one who left last comes first. */
	readonly formerMembers: readonly RuntimeFormerMember[];
	/** The Account these Items belong to, as the Runtime itself names it. */
	readonly accountId: string | null;
	/**
	 * The Vaults behind those Items.
	 */
	readonly vaults: readonly RuntimeVaultOption[];
	/** The colour a new Vault gets when nobody chooses one. */
	readonly nextVaultColor: VaultColor | null;
	readonly state: RuntimeItemsState;
	/** The semantic code behind an unavailable list. Never the Rust diagnostic text. */
	readonly code: RuntimeErrorCode | null;
}

const NOTHING = {
	items: NO_ITEMS,
	listedItems: NO_ITEMS,
	trashedItems: NO_ITEMS,
	unreadable: [],
	unsaved: [],
	formerMembers: [],
	leakCheck: { isOn: false, checkedAt: null },
	hidesWebsiteIcons: true,
	accountId: null,
	vaults: NO_VAULTS,
	nextVaultColor: null,
	code: null,
} satisfies Omit<RuntimeItemsView, "state">;

/** Somebody who lost access to Vaults that this person manages, with the Items to change. */
export interface RuntimeFormerMember extends Omit<FormerMember, "passwords"> {
	readonly passwords: readonly {
		readonly item: RuntimeListItem;
		/** The person could not see `item`, but this one, which had the same password. */
		readonly sameAs: RuntimeListItem | null;
	}[];
}

function formerMembers(
	people: readonly FormerMember[],
	items: readonly RuntimeListItem[],
): readonly RuntimeFormerMember[] {
	if (people.length === 0) return [];
	const byId = new Map(items.map((item) => [item.id, item]));
	return people.map((person) => ({
		...person,
		passwords: person.passwords.flatMap(({ itemId, sameAs }) => {
			const item = byId.get(itemId);
			return item
				? [{ item, sameAs: (sameAs && byId.get(sameAs)) || null }]
				: [];
		}),
	}));
}

/**
 * Folds the Device session and the Items observation into one answer.
 *
 * The session decides first: an Account that is locked has Items, and saying so is the
 * difference between a lock screen and an empty list. Only an unlocked Account gets as far
 * as reading the observation, and an observation that answers `AUTHENTICATION_REQUIRED`
 * means the Account locked underneath it — a lock, not a failure.
 */
export function deriveRuntimeItemsView(
	session: RuntimeSessionSnapshot,
	items: RuntimeSnapshot<ItemsProjection>,
): RuntimeItemsView {
	if (session.state !== "unlocked")
		return { ...NOTHING, state: session.state, code: session.code };
	if (items.state === "ready") {
		const mapped = mapRuntimeItemsProjection(items.value);
		const saved = mapped.filter((item) => item.unsaved === null);
		return {
			items: saved.filter((item) => item.deletedAt == null),
			listedItems: mapped.filter(
				(item) => item.unsaved !== null || item.deletedAt == null,
			),
			trashedItems: saved.filter((item) => item.deletedAt != null),
			unreadable: items.value.unreadable ?? [],
			unsaved: items.value.unsaved ?? [],
			formerMembers: formerMembers(items.value.formerMembers ?? [], saved),
			leakCheck: {
				isOn: items.value.leakCheck?.isOn ?? false,
				checkedAt: items.value.leakCheck?.checkedAt ?? null,
			},
			hidesWebsiteIcons:
				session.accounts.find(
					({ accountId }) => accountId === items.value.accountId,
				)?.hidesWebsiteIcons ?? false,
			accountId: items.value.accountId,
			vaults: mapRuntimeVaults(items.value),
			nextVaultColor: items.value.nextVaultColor,
			state: "ready",
			code: null,
		};
	}
	if (items.state === "failed")
		return {
			...NOTHING,
			state:
				items.code === "AUTHENTICATION_REQUIRED" ? "locked" : "unavailable",
			code: items.code,
		};
	return { ...NOTHING, state: "loading" };
}

/**
 * What is known about the password of an Item: it is in a data leak, it is in none, or nobody has
 * answered yet. `null` for an Item without a password, and for all of them while the check is off.
 */
export type PasswordLeak = "leaked" | "clear" | "unchecked" | null;

function leaks({ leakCheck }: ItemsProjection) {
	const leaked = new Set(leakCheck?.leaked);
	const unchecked = new Set(leakCheck?.unchecked);
	return (item: ItemsProjection["items"][number]): PasswordLeak => {
		const { category, data } = item.data;
		if (!leakCheck?.isOn || category !== "login" || !data.password) return null;
		if (item.unsaved || item.deletedAt) return null;
		if (leaked.has(item.itemId)) return "leaked";
		return unchecked.has(item.itemId) ? "unchecked" : "clear";
	};
}

/**
 * Maps a Runtime Items projection onto the existing list shape. Filter, sort, and render
 * stay in the host ItemList.
 *
 * Host form/list adaptation lives above the Runtime protocol. The returned presentation type
 * is inferred here, so UI reuse does not import a legacy repository or invent another protocol.
 */
export function mapRuntimeItemsProjection(projection: ItemsProjection) {
	const vaults = new Map(
		projection.vaults.map((vault) => [vault.vaultId, vault]),
	);
	const leakOf = leaks(projection);
	return projection.items.map((item) => ({
		id: item.itemId,
		accountId: item.accountId,
		vaultId: item.vaultId,
		...toHostItemData(item.data.data),
		urls: "urls" in item.data.data ? (item.data.data.urls ?? []) : [],
		tags: item.data.data.tags ?? [],
		category: hostItemCategory(item.data.category),
		favorite: item.favorite === true,
		/** It makes one-time codes. Core has their key. */
		hasTotp: item.hasTotp === true,
		createdAt: item.createdAt,
		updatedAt: item.updatedAt,
		/** Who made the change of `updatedAt`. */
		changedBy: item.changedBy,
		/** When this person used it last on this Device, or `null`. */
		lastUsedAt: projection.lastUsed.items[item.itemId] ?? null,
		runtimeStatus: item.status,
		leak: leakOf(item),
		/** What an edit of this entry builds on. */
		projection: item,
		/** Set when this entry is a change that the Server refused. Its id names no Item then. */
		unsaved: item.unsaved ?? null,
		/** What this person wrote at the same time as somebody else, until they say which counts. */
		ownVersion: item.ownVersion
			? {
					...toHostItemData(item.ownVersion.data.data),
					operationId: item.ownVersion.operationId,
					changedAt: item.ownVersion.changedAt,
					/** It makes one-time codes. A different key is `totpSecret` in `differs`. */
					hasTotp: item.ownVersion.hasTotp === true,
					/** The names of the fields that say something else than this entry. */
					differs: item.ownVersion.differs,
				}
			: null,
		deletedAt: item.deletedAt ?? null,
		attachments: item.attachments?.map((attachment) => ({
			id: attachment.attachmentId,
			accountId: attachment.accountId,
			itemId: attachment.itemId,
			vaultId: attachment.vaultId,
			name: attachment.name,
			contentType: attachment.contentType,
			fileSize: attachment.fileSize,
			uploadedBy: attachment.uploadedBy,
			createdAt: attachment.createdAt,
		})),
		// The Runtime names the Vault in the same projection, so the dashboard, the
		// security report and the list all read one source. An Item whose Vault the
		// projection does not carry keeps an empty name rather than borrowing another
		// Vault's: a wrong Vault label in a password manager is worse than none.
		vault: {
			id: item.vaultId,
			name: vaults.get(item.vaultId)?.name ?? "",
			type: vaults.get(item.vaultId)?.vaultType ?? "personal",
			shortForm: vaults.get(item.vaultId)?.shortForm ?? null,
			color: vaults.get(item.vaultId)?.color ?? null,
			icon: vaults.get(item.vaultId)?.icon ?? null,
			imageUrl: vaults.get(item.vaultId)?.imageUrl ?? null,
		},
	}));
}

/** Keep host category spelling checked against both closed type definitions. */
function hostItemCategory(category: PublicItemDraft["category"]): ItemCategory {
	return category === "authenticator" ? "totp" : category;
}

/** The generated protocol uses null for absent optional fields; host forms use undefined. */
function toHostItemData(
	data: ItemsProjection["items"][number]["data"]["data"],
): PublicDecryptedItemData {
	function optionalFields(value: unknown): unknown {
		if (Array.isArray(value)) return value.map(optionalFields);
		if (value !== null && typeof value === "object")
			return Object.fromEntries(
				Object.entries(value)
					.filter(([, entry]) => entry !== null)
					.map(([key, entry]) => [key, optionalFields(entry)]),
			);
		return value;
	}
	return optionalFields(data) as PublicDecryptedItemData;
}

/** The Vaults of one projection, in the shape the existing item form reads. */
export function mapRuntimeVaults(
	projection: ItemsProjection,
): RuntimeVaultOption[] {
	return projection.vaults.map((vault) => ({
		id: vault.vaultId,
		name: vault.name,
		shortForm: vault.shortForm ?? null,
		color: vault.color,
		type: vault.vaultType,
		icon: vault.icon ?? null,
		imageUrl: vault.imageUrl ?? null,
		role: vault.role,
		// Every role but read-only may write an Item. The Runtime publishes the role and
		// the host asks its own question of it, so "may I write here" is answered once.
		writable: vault.role !== "read-only",
		isWaiting: vault.isWaiting ?? false,
		// A key that is not confirmed cannot be replaced yet, so there is one notice at a time.
		needsNewKey:
			vault.keyRotationDue &&
			vault.unconfirmedKeyId === undefined &&
			(vault.role === "owner" || vault.role === "admin"),
		unconfirmedKeyId:
			vault.role === "read-only" ? null : (vault.unconfirmedKeyId ?? null),
		isKeyNotMadeByYou: vault.unconfirmedKeyReason === "notMadeByYou",
		lastUsedAt: projection.lastUsed.vaults[vault.vaultId] ?? null,
		members: vault.members,
		accountId: projection.accountId,
	}));
}

/** One Vault by id, or `null` when this Account does not hold it. Never a guess. */
export function findRuntimeVault(
	vaults: readonly RuntimeVaultOption[],
	vaultId: string,
): RuntimeVaultOption | null {
	return vaults.find((vault) => vault.id === vaultId) ?? null;
}

/** Writable Runtime Vaults offered by the Item forms. */
export function creatableVaults(
	vaults: readonly RuntimeVaultOption[],
): RuntimeVaultOption[] {
	return vaults.filter((vault) => vault.writable);
}

/** Whether this Device may write the Items of one Vault. An unknown Vault may not. */
export function canWriteVault(
	vaults: readonly RuntimeVaultOption[],
	vaultId: string,
): boolean {
	return vaults.some((vault) => vault.id === vaultId && vault.writable);
}

/** Preserve category data at the generated Runtime boundary. */
export function toRuntimeItemDraft(
	category: ItemCategory,
	data: DecryptedItemData,
): EditableItemDraft {
	if (category === "login") {
		const { passkeys, ...editable } = data;
		if (passkeys && passkeys.length > 0)
			throw new Error("Use the credential import to add passkeys");
		return { category, data: editable } as EditableItemDraft;
	}
	if (category === "secure-note")
		return { category, data: { ...data, note: data.note ?? "" } };
	if (category === "totp")
		return {
			category: "authenticator",
			data: { ...data, totpSecret: data.totpSecret ?? "" },
		};
	return { category, data } as EditableItemDraft;
}
