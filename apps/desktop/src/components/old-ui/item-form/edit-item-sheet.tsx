import { useI18n } from "@bittery/i18n/react";
import type {
	DecryptedItemData,
	ItemCategory,
	PublicDecryptedItemData,
} from "@bittery/shared/types";
import {
	Dialog,
	DialogContent,
	DialogDescription,
	DialogHeader,
	DialogTitle,
} from "@bittery/ui";
import { ItemForm, type ItemFormProps } from "./item-form";

type EditableItem = PublicDecryptedItemData & {
	category: ItemCategory;
	vaultId: string;
};

interface EditItemSheetProps {
	open: boolean;
	onOpenChange: (open: boolean) => void;
	item: EditableItem | null;
	onUpdateItem: (data: DecryptedItemData) => Promise<void>;
	isSubmitting?: boolean;
	tagChoices?: ItemFormProps["tagChoices"];
	description?: string;
	dataTestId?: string;
}

export function EditItemSheet({
	open,
	onOpenChange,
	item,
	onUpdateItem,
	isSubmitting,
	tagChoices,
	description,
	dataTestId = "edit-item-sheet",
}: EditItemSheetProps) {
	const { m } = useI18n();

	return (
		<Dialog open={open} onOpenChange={onOpenChange}>
			<DialogContent
				className="w-[min(41rem,100%-2rem)] gap-0 overflow-hidden px-0 after:hidden phone:px-0"
				data-testid={dataTestId}
			>
				<DialogHeader className="px-6 pb-4 phone:px-5 phone:pl-13">
					<div className="flex flex-col gap-1 pr-8">
						<DialogTitle>
							{m.vaults_detail_edit_item_dialog_title()}
						</DialogTitle>
						<DialogDescription>
							{description ?? m.vaults_detail_edit_item_dialog_description()}
						</DialogDescription>
					</div>
				</DialogHeader>

				<div className="flex min-h-0 flex-1 flex-col">
					{item && (
						<ItemForm
							tagChoices={tagChoices}
							mode="edit"
							category={item.category}
							initialData={item}
							onSubmit={async (data) => {
								await onUpdateItem(data as DecryptedItemData);
							}}
							onCancel={() => onOpenChange(false)}
							isSubmitting={isSubmitting}
							submitLabel={m.vaults_detail_edit_item_dialog_action_submit()}
							selectedVaultId={item.vaultId}
						/>
					)}
				</div>
			</DialogContent>
		</Dialog>
	);
}
