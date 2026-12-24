import type { VaultOption } from "@bittery/client-runtime/presentation";
import type { ItemCategory } from "@bittery/shared/types";
import type { Choice } from "@bittery/ui";
import { useState } from "react";
import { CreditCardForm, type CreditCardFormData } from "./credit-card-form";
import { IdentityForm, type IdentityFormData } from "./identity-form";
import { LoginForm, type LoginFormData } from "./login-form";
import { SecureNoteForm, type SecureNoteFormData } from "./secure-note-form";
import { TagsField } from "./shared";
import { TotpForm, type TotpFormData } from "./totp-form";

export type { CustomField } from "@bittery/shared/types";
/** ItemForm's Vault prop, owned by `client-runtime`; kept here for hosts like Mobile without it. */
export type {
	CreditCardFormData,
	IdentityFormData,
	LoginFormData,
	SecureNoteFormData,
	TotpFormData,
	VaultOption,
};

export interface ItemFormProps {
	mode?: "create" | "edit";
	category: ItemCategory;
	initialData?: Partial<
		| LoginFormData
		| SecureNoteFormData
		| CreditCardFormData
		| IdentityFormData
		| TotpFormData
	>;
	onSubmit: (
		data:
			| LoginFormData
			| SecureNoteFormData
			| CreditCardFormData
			| IdentityFormData
			| TotpFormData,
		vaultId: string,
	) => Promise<void> | void;
	onCancel: () => void;
	submitLabel?: string;
	cancelLabel?: string;
	isSubmitting?: boolean;
	vaults?: VaultOption[];
	selectedVaultId?: string;
	/** Every tag of the Account. Without them the form leaves the tags as they are. */
	tagChoices?: readonly Choice[];
}

export function ItemForm({ tagChoices, ...given }: ItemFormProps) {
	const before = given.initialData?.tags;
	const [tags, setTags] = useState(before ?? []);
	const { mode, category, initialData, ...props } = {
		...given,
		onSubmit: ((data, vaultId) =>
			given.onSubmit(
				tagChoices && (tags.length > 0 || before) ? { ...data, tags } : data,
				vaultId,
			)) satisfies ItemFormProps["onSubmit"],
		tagsField: tagChoices && (
			<TagsField tags={tags} choices={tagChoices} onChange={setTags} />
		),
	};
	switch (category) {
		case "login":
			return (
				<LoginForm
					initialData={initialData as Partial<LoginFormData>}
					{...props}
				/>
			);
		case "credit-card":
			return (
				<CreditCardForm
					allowIncomplete={mode === "edit"}
					initialData={initialData as Partial<CreditCardFormData>}
					{...props}
				/>
			);
		case "identity":
			return (
				<IdentityForm
					initialData={initialData as Partial<IdentityFormData>}
					{...props}
				/>
			);
		case "totp":
			return (
				<TotpForm
					initialData={initialData as Partial<TotpFormData>}
					{...props}
				/>
			);
		case "secure-note":
			return (
				<SecureNoteForm
					initialData={initialData as Partial<SecureNoteFormData>}
					{...props}
				/>
			);
	}
}
