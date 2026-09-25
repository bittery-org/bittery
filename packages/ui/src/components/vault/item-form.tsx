import type { VaultOption } from "@bittery/client-runtime/presentation";
import type { ItemCategory } from "@bittery/shared/types";
import {
	CreditCardForm,
	type CreditCardFormData,
} from "./item-categories/credit-card-form";
import {
	IdentityForm,
	type IdentityFormData,
} from "./item-categories/identity-form";
import { LoginForm, type LoginFormData } from "./item-categories/login-form";
import {
	SecureNoteForm,
	type SecureNoteFormData,
} from "./item-categories/secure-note-form";
import { TotpForm, type TotpFormData } from "./item-categories/totp-form";

export type {
	CreditCardFormData,
	IdentityFormData,
	LoginFormData,
	SecureNoteFormData,
	TotpFormData,
};
export type { CustomField } from "./types";
/** ItemForm's Vault prop, owned by `client-runtime`; kept here for hosts like Mobile without it. */
export type { VaultOption };

interface ItemFormProps {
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
}

export function ItemForm(props: ItemFormProps) {
	if (props.category === "login") {
		return (
			<LoginForm
				initialData={props.initialData as Partial<LoginFormData>}
				onSubmit={props.onSubmit}
				onCancel={props.onCancel}
				submitLabel={props.submitLabel}
				cancelLabel={props.cancelLabel}
				isSubmitting={props.isSubmitting}
				vaults={props.vaults}
				selectedVaultId={props.selectedVaultId}
			/>
		);
	}
	if (props.category === "credit-card") {
		return (
			<CreditCardForm
				allowIncomplete={props.mode === "edit"}
				initialData={props.initialData as Partial<CreditCardFormData>}
				onSubmit={props.onSubmit}
				onCancel={props.onCancel}
				submitLabel={props.submitLabel}
				cancelLabel={props.cancelLabel}
				isSubmitting={props.isSubmitting}
				vaults={props.vaults}
				selectedVaultId={props.selectedVaultId}
			/>
		);
	}
	if (props.category === "identity") {
		return (
			<IdentityForm
				initialData={props.initialData as Partial<IdentityFormData>}
				onSubmit={props.onSubmit}
				onCancel={props.onCancel}
				submitLabel={props.submitLabel}
				cancelLabel={props.cancelLabel}
				isSubmitting={props.isSubmitting}
				vaults={props.vaults}
				selectedVaultId={props.selectedVaultId}
			/>
		);
	}
	if (props.category === "totp") {
		return (
			<TotpForm
				initialData={props.initialData as Partial<TotpFormData>}
				onSubmit={props.onSubmit}
				onCancel={props.onCancel}
				submitLabel={props.submitLabel}
				cancelLabel={props.cancelLabel}
				isSubmitting={props.isSubmitting}
				vaults={props.vaults}
				selectedVaultId={props.selectedVaultId}
			/>
		);
	}
	return (
		<SecureNoteForm
			initialData={props.initialData as Partial<SecureNoteFormData>}
			onSubmit={props.onSubmit}
			onCancel={props.onCancel}
			submitLabel={props.submitLabel}
			cancelLabel={props.cancelLabel}
			isSubmitting={props.isSubmitting}
			vaults={props.vaults}
			selectedVaultId={props.selectedVaultId}
		/>
	);
}
