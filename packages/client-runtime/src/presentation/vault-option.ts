import type { VaultColor } from "../../generated/runtime-protocol/contract";

/** A Vault in the shape the Item forms and Vault pickers read. */
export interface VaultOption {
	id: string;
	name: string;
	/** The initials of a customer, for example. Two Vaults may have the same one. */
	shortForm: string | null;
	color: VaultColor;
	type: "personal" | "team";
	icon?: string | null;
	imageUrl?: string | null;
}
