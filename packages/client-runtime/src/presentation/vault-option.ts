/** A Vault in the shape the Item forms and Vault pickers read. */
export interface VaultOption {
	id: string;
	name: string;
	type: "personal" | "team";
	icon?: string | null;
	imageUrl?: string | null;
}
