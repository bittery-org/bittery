import type { RuntimeVaultOption } from "@bittery/client-runtime/presentation";
import { useI18n } from "@bittery/i18n/react";
import { type Choice, ColorSign, cn, type SignColor } from "@bittery/ui";
import { IconFolder } from "@bittery/ui/icons";
import { peopleCount } from "./people";
import { vaultIcons } from "./vault-icons";

interface VaultFace {
	color: SignColor;
	icon?: string | null;
	imageUrl?: string | null;
}

/** The face of a Vault, alone in a line or on a tile. */
export function VaultSign({
	vault,
	look,
	className,
}: {
	vault: VaultFace;
	look?: "line" | "tile";
	className?: string;
}) {
	const Icon =
		vaultIcons.find(({ value }) => value === vault.icon)?.Icon ?? IconFolder;
	return (
		<ColorSign
			color={vault.color}
			sign={<Icon />}
			picture={vault.imageUrl}
			look={look}
			className={cn("loses-color", className)}
		/>
	);
}

/** One's own Vaults first, then the shared ones, each by name. */
export function sortedVaults(
	vaults: readonly RuntimeVaultOption[],
): RuntimeVaultOption[] {
	const { compare } = new Intl.Collator(undefined, { numeric: true });
	return [...vaults].sort(
		(a, b) =>
			Number(a.type === "team") - Number(b.type === "team") ||
			compare(a.name, b.name),
	);
}

/** So many of the Vaults used last stand on top where somebody chooses one. */
export const MOST_RECENT = 6;

export const vaultChoices = (vaults: readonly RuntimeVaultOption[]): Choice[] =>
	vaults.map((vault) => ({
		value: vault.id,
		label: vault.name,
		sign: <VaultSign vault={vault} />,
		alias: vault.shortForm ?? undefined,
	}));

/** The same where somebody puts something into a Vault. Then it matters who sees it there. */
export function useVaultChoices(
	vaults: readonly RuntimeVaultOption[],
): Choice[] {
	const { m } = useI18n();
	const noteOf = (vault: RuntimeVaultOption | undefined) => {
		const count = vault ? peopleCount(vault) : 1;
		return count === 1 ? m.vault_you_alone() : m.vault_people({ count });
	};
	return vaultChoices(vaults).map((choice, index) => ({
		...choice,
		note: noteOf(vaults[index]),
	}));
}
