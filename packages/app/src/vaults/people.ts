import type { RuntimeVaultOption } from "@bittery/client-runtime/presentation";
import { m } from "@bittery/i18n/paraglide/messages";
import { getLocale } from "@bittery/i18n/paraglide/runtime";

type Vault = Pick<RuntimeVaultOption, "members">;

export const firstNameOf = (name: string) => name.split(" ")[0] || name;

/** "you, Jonas and Mila". From `shown` + 2 names on it says "and 3 more". */
export function peopleWord(names: readonly string[], shown = 4): string {
	const isAll = names.length <= shown + 1;
	return new Intl.ListFormat(getLocale(), { type: "conjunction" }).format(
		isAll
			? names
			: [
					...names.slice(0, shown),
					m.more_people({ count: names.length - shown }),
				],
	);
}

/** How many see a Vault. For a moment a new one does not name anybody, and then it is whoever made it. */
export const peopleCount = ({ members }: Vault) => Math.max(1, members.length);

/** "Visible to you, Jonas and Mila", and shorter where there is little room. */
export function seenBy(vault: Vault, isShort = false): string {
	if (peopleCount(vault) === 1) return m.vault_seen_by_you();
	const names = vault.members.map(({ isYou, name }) =>
		isYou ? m.you() : firstNameOf(name),
	);
	return isShort
		? m.vault_for({ people: peopleWord(names, 2) })
		: m.vault_seen_by({ people: peopleWord(names) });
}

/**
 * Whom the person has not confirmed on this Device. The Server says who is in a Vault, and a new key would go
 * to all of them, so whoever replaces it has to see these first.
 */
export const strangersIn = ({
	members,
	needsNewKey,
}: Pick<RuntimeVaultOption, "members" | "needsNewKey">) =>
	needsNewKey ? members.filter(({ isUnconfirmed }) => isUnconfirmed) : [];

/** Whoever looks after a Vault, besides the person who asks. */
export function hostOf({ members }: Vault): string | undefined {
	const others = members.filter(({ isYou }) => !isYou);
	return (
		others.find(({ role }) => role === "owner") ??
		others.find(({ role }) => role === "admin")
	)?.name;
}
