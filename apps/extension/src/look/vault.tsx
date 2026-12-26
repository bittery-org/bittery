import { VaultSign } from "@bittery/app/for-extension";
import { cn, type SignColor } from "@bittery/ui";
import type { VaultFace } from "@/runtime/save-messages";

/** The sign of a Vault, alone in a line or as the picture of a row. */
export const FaceSign = ({
	vault,
	look,
	className,
}: {
	vault: VaultFace;
	look?: "tile";
	className?: string;
}) => (
	<VaultSign
		vault={{ ...vault, color: vault.color as SignColor }}
		look={look}
		className={look === "tile" ? cn("size-tile", className) : className}
	/>
);
