import type { RuntimeFormerMember } from "@bittery/client-runtime/presentation";
import { type Item, useItems } from "../items/items-provider";
import {
	PROTECTION_ORDER,
	type Protected,
	protectedBy,
} from "../security/protects";

export type SeenPassword = RuntimeFormerMember["passwords"][number];

/** What of the passwords belongs together: what they open, those in danger already, and the rest. */
export type SeenKind = Protected | "unsafe" | "rest";

export interface SeenGroup {
	kind: SeenKind;
	passwords: readonly SeenPassword[];
}

/** How many somebody could see, those included that are done. */
export const countOf = ({ passwords, handled }: RuntimeFormerMember) =>
	passwords.length + handled;

/** The one whose former access concerns this Item. */
export const useWhoSaw = (item: Item): RuntimeFormerMember | undefined =>
	useItems().formerMembers.find(({ passwords }) =>
		passwords.some((each) => each.item.id === item.id),
	);

/** What matters most comes first. Inside a group Vaults stay together, in the order of the app. */
export function groupPasswords(
	passwords: readonly SeenPassword[],
	isUnsafe: (item: Item) => boolean,
	vaultIds: readonly string[],
): SeenGroup[] {
	const kindOf = ({ item }: SeenPassword): SeenKind =>
		protectedBy(item) ?? (isUnsafe(item) ? "unsafe" : "rest");
	const place = new Map(vaultIds.map((id, index) => [id, index]));
	const placeOf = ({ item }: SeenPassword) =>
		place.get(item.vaultId) ?? vaultIds.length;
	const sorted = [...passwords].sort(
		(a, b) =>
			placeOf(a) - placeOf(b) || a.item.title.localeCompare(b.item.title),
	);
	const groups = new Map<SeenKind, SeenPassword[]>(
		[...PROTECTION_ORDER, "unsafe" as const, "rest" as const].map((kind) => [
			kind,
			[],
		]),
	);
	for (const password of sorted) groups.get(kindOf(password))?.push(password);
	return [...groups]
		.filter(([, found]) => found.length > 0)
		.map(([kind, found]) => ({ kind, passwords: found }));
}
