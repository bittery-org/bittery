import type { RuntimeVaultOption } from "@bittery/client-runtime/presentation";
import { type Choice, ColorSign, cn, type SignColor } from "@bittery/ui";
import { IconFolder } from "@bittery/ui/icons";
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

export const vaultChoices = (vaults: readonly RuntimeVaultOption[]): Choice[] =>
	vaults.map((vault) => ({
		value: vault.id,
		label: vault.name,
		sign: <VaultSign vault={vault} />,
	}));
