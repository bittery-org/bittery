import type {
	CreditCardDisplayData,
	CustomField,
	IdentityDisplayData,
	ItemCategory,
	LoginDisplayData,
	SecureNoteDisplayData,
	TotpDisplayData,
} from "@bittery/shared/types";

export type {
	CreditCardDisplayData,
	CustomField,
	IdentityDisplayData,
	LoginDisplayData,
	SecureNoteDisplayData,
	TotpDisplayData,
};

export type ItemDetailData =
	| LoginDisplayData
	| SecureNoteDisplayData
	| CreditCardDisplayData
	| IdentityDisplayData
	| TotpDisplayData;

export interface ItemDetailProps {
	category: ItemCategory;
	data: ItemDetailData;
	icon?: React.ReactNode;
	onEdit?: () => void;
	onDelete?: () => void;
	onRemovePasskey?: (credentialId: string) => Promise<void> | void;
	onTagsChange?: (tags: string[]) => void;
	onTagClick?: (tagName: string) => void;
	availableTags?: string[];
	isUpdatingTags?: boolean;
	onOpenUrl?: (url: string) => void;
}

export interface CategoryDetailProps<T> {
	data: T;
	icon?: React.ReactNode;
	onEdit?: () => void;
	onDelete?: () => void;
	onRemovePasskey?: (credentialId: string) => Promise<void> | void;
	onTagsChange?: (tags: string[]) => void;
	onTagClick?: (tagName: string) => void;
	availableTags?: string[];
	isUpdatingTags?: boolean;
	onOpenUrl?: (url: string) => void;
}
