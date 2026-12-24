import { errorText } from "@bittery/client-runtime/presentation";
import { useI18n } from "@bittery/i18n/react";
import { toast } from "@bittery/ui";
import { useForm } from "@tanstack/react-form";
import {
	type BaseFormProps,
	FormSection,
	FormWrapper,
	NotesField,
	TitleField,
	useFormVault,
} from "./shared";

export interface SecureNoteFormData {
	title: string;
	note: string;
	tags?: string[];
}

interface SecureNoteFormProps extends BaseFormProps {
	initialData?: Partial<SecureNoteFormData>;
	onSubmit: (data: SecureNoteFormData, vaultId: string) => Promise<void> | void;
}

export function SecureNoteForm({
	initialData,
	onSubmit,
	onCancel,
	submitLabel,
	cancelLabel,
	isSubmitting = false,
	vaults = [],
	selectedVaultId,
	tagsField,
}: SecureNoteFormProps) {
	const { m } = useI18n();
	const { currentVaultId, setCurrentVaultId } = useFormVault(
		vaults,
		selectedVaultId,
	);

	const form = useForm({
		defaultValues: {
			title: initialData?.title || "",
			note: initialData?.note || "",
		},
		onSubmit: async ({ value }) => {
			try {
				const submitData: SecureNoteFormData = {
					...value,
					tags: initialData?.tags,
				};
				await onSubmit(submitData, currentVaultId);
			} catch (error) {
				toast.error(errorText(error));
			}
		},
	});

	return (
		<FormWrapper
			tagsField={tagsField}
			onSubmit={form.handleSubmit}
			onCancel={onCancel}
			submitLabel={submitLabel}
			cancelLabel={cancelLabel}
			isSubmitting={isSubmitting}
			vaults={vaults}
			currentVaultId={currentVaultId}
			onVaultChange={setCurrentVaultId}
		>
			<FormSection>
				<form.Field name="title">
					{(field) => (
						<TitleField
							field={field}
							placeholder={m.vaults_detail_items_form_secure_note_placeholder_title()}
							autoFocus={!field.state.value}
						/>
					)}
				</form.Field>
			</FormSection>

			<FormSection>
				<form.Field name="note">
					{(field) => (
						<NotesField
							field={field as any}
							label={m.vaults_detail_items_form_secure_note_field_note_content_required()}
							placeholder={m.vaults_detail_items_form_secure_note_placeholder_note_content()}
							rows={12}
						/>
					)}
				</form.Field>
			</FormSection>
		</FormWrapper>
	);
}
