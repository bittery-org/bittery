import type { CompiledMessages } from "@bittery/i18n";
import { useI18n } from "@bittery/i18n/react";
import type { DecryptedItemData, ItemCategory } from "@bittery/shared/types";
import {
	Dialog,
	DialogContent,
	DialogDescription,
	DialogHeader,
	DialogTitle,
	toast,
} from "@bittery/ui";
import {
	IconChevronRight,
	IconContact,
	IconCreditCard,
	IconFileLock,
	IconKey,
	IconSmartphone,
} from "@bittery/ui/icons";
import { useState } from "react";
import { ItemForm, type ItemFormProps, type VaultOption } from "./item-form";

interface CreateItemSheetProps {
	open: boolean;
	onOpenChange: (open: boolean) => void;
	vaults: VaultOption[];
	selectedVaultId?: string;
	/** Pre-fills the website field of the login form (e.g. from the browser extension's active tab). */
	initialUrl?: string;
	/** What somebody was looking for and did not find. */
	initialTitle?: string;
	tagChoices?: ItemFormProps["tagChoices"];
	onCreateItem: (
		data: DecryptedItemData,
		vaultId: string,
		category: ItemCategory,
	) => Promise<void>;
}

const categories = [
	{
		type: "login" as const,
		icon: IconKey,
	},
	{
		type: "totp" as const,
		icon: IconSmartphone,
	},
	{
		type: "secure-note" as const,
		icon: IconFileLock,
	},
	{
		type: "credit-card" as const,
		icon: IconCreditCard,
	},
	{
		type: "identity" as const,
		icon: IconContact,
	},
];

function getCategoryTitle(category: ItemCategory, m: CompiledMessages) {
	switch (category) {
		case "login":
			return m.vaults_detail_items_category_login_title();
		case "totp":
			return m.vaults_detail_items_category_totp_title();
		case "secure-note":
			return m.vaults_detail_items_category_secure_note_title();
		case "credit-card":
			return m.vaults_detail_items_category_credit_card_title();
		case "identity":
			return m.vaults_detail_items_category_identity_title();
		default:
			return category;
	}
}

function getCategoryDescription(category: ItemCategory, m: CompiledMessages) {
	switch (category) {
		case "login":
			return m.vaults_detail_items_create_sheet_category_login_description();
		case "totp":
			return m.vaults_detail_items_create_sheet_category_totp_description();
		case "secure-note":
			return m.vaults_detail_items_create_sheet_category_secure_note_description();
		case "credit-card":
			return m.vaults_detail_items_create_sheet_category_credit_card_description();
		case "identity":
			return m.vaults_detail_items_create_sheet_category_identity_description();
		default:
			return "";
	}
}

export function CreateItemSheet({
	open,
	onOpenChange,
	vaults,
	selectedVaultId,
	initialUrl,
	initialTitle = "",
	onCreateItem,
	tagChoices,
}: CreateItemSheetProps) {
	const { m } = useI18n();
	const [step, setStep] = useState<1 | 2>(1);
	const [selectedCategory, setSelectedCategory] =
		useState<ItemCategory>("login");
	const [isSubmitting, setIsSubmitting] = useState(false);

	const SelectedCategoryIcon =
		categories.find((category) => category.type === selectedCategory)?.icon ??
		IconKey;

	const handleReset = () => {
		setStep(1);
		setSelectedCategory("login");
		setIsSubmitting(false);
	};

	const handleCategorySelect = (category: ItemCategory) => {
		setSelectedCategory(category);
		setStep(2);
	};

	const handleBack = () => {
		setStep(1);
	};

	const handleSubmit = async (data: DecryptedItemData, vaultId: string) => {
		if (!vaultId) {
			toast.error(m.vaults_detail_items_create_sheet_toast_no_vault_selected());
			return;
		}

		setIsSubmitting(true);
		try {
			await onCreateItem(data, vaultId, selectedCategory);
			handleReset();
		} finally {
			setIsSubmitting(false);
		}
	};

	const handleCancel = () => {
		if (step === 2) {
			handleBack();
		} else {
			onOpenChange(false);
			setTimeout(handleReset, 200);
		}
	};

	return (
		<Dialog
			open={open}
			onOpenChange={(newOpen) => {
				onOpenChange(newOpen);
				if (!newOpen) {
					setTimeout(handleReset, 200);
				}
			}}
		>
			<DialogContent
				className="w-[min(41rem,100%-2rem)] gap-0 overflow-hidden px-0 after:hidden phone:px-0"
				data-testid="create-item-sheet"
			>
				<DialogHeader className="px-6 pb-4 phone:px-5 phone:pl-13">
					{step === 1 ? (
						<div className="flex flex-col gap-1 pr-8">
							<DialogTitle>
								{m.vaults_detail_items_create_sheet_title_default()}
							</DialogTitle>
							<DialogDescription>
								{m.vaults_detail_items_create_sheet_description_default()}
							</DialogDescription>
						</div>
					) : (
						<DialogTitle className="flex items-center gap-2.5">
							<SelectedCategoryIcon className="size-5 text-ink-soft" />
							{m.vaults_detail_items_create_sheet_title_selected({
								category: getCategoryTitle(selectedCategory, m),
							})}
						</DialogTitle>
					)}
				</DialogHeader>

				{step === 1 ? (
					<div className="flex-1 overflow-y-auto px-6 py-5">
						<div className="flex flex-col gap-1">
							{categories.map((category) => (
								<button
									key={category.type}
									type="button"
									onClick={() => handleCategorySelect(category.type)}
									data-testid={`item-category-${category.type}`}
									className="group flex items-center gap-3.5 rounded-in px-3 py-3 text-left transition-colors hover:bg-hover"
								>
									<span className="grid size-9 shrink-0 place-items-center rounded-mark bg-quiet text-ink-soft shadow-tile">
										<category.icon className="size-4.5" />
									</span>
									<span className="flex min-w-0 flex-1 flex-col gap-0.5">
										<span className="font-medium text-foreground text-sm">
											{getCategoryTitle(category.type, m)}
										</span>
										<span className="text-muted-foreground text-xs">
											{getCategoryDescription(category.type, m)}
										</span>
									</span>
									<IconChevronRight className="size-4 shrink-0 text-muted-foreground opacity-0 transition-opacity group-hover:opacity-100 group-focus-visible:opacity-100" />
								</button>
							))}
						</div>
					</div>
				) : (
					<div className="flex min-h-0 flex-1 flex-col">
						<ItemForm
							tagChoices={tagChoices}
							category={selectedCategory}
							initialData={{
								title: initialTitle,
								...(selectedCategory === "login" && { url: initialUrl }),
							}}
							onSubmit={handleSubmit}
							onCancel={handleCancel}
							submitLabel={m.vaults_detail_items_form_action_create()}
							cancelLabel={m.vaults_detail_items_create_sheet_action_back()}
							isSubmitting={isSubmitting}
							vaults={vaults}
							selectedVaultId={selectedVaultId}
						/>
					</div>
				)}
			</DialogContent>
		</Dialog>
	);
}
