import { useI18n } from "@bittery/i18n/react";
import { cn, Field, GroupedInput, plain } from "@bittery/ui";
import { useItems } from "../items/items-provider";

const LONGEST = 5;

const asShortForm = (text: string) =>
	text
		.normalize("NFC")
		.toUpperCase()
		.replace(/[^\p{L}\p{N}]/gu, "")
		.slice(0, LONGEST);

/** Nothing is fine, and one letter is not enough to find something with. */
export const isShortFormFine = (text: string) => text.length !== 1;

/** A few letters that lead to a Vault from the search, like the initials of a customer. */
export function ShortFormLine({
	value,
	onChange,
	vaultId,
	isWrong,
}: {
	value: string;
	onChange: (value: string) => void;
	/** The Vault itself, if it is there already. */
	vaultId?: string;
	isWrong: boolean;
}) {
	const { m } = useI18n();
	const { sortedVaults } = useItems();
	const twin = sortedVaults.find(
		({ id, shortForm }) =>
			id !== vaultId && shortForm && plain(shortForm) === plain(value),
	);
	return (
		<Field
			label={m.short_form()}
			error={isWrong && m.short_form_wrong()}
			hint={
				twin
					? m.short_form_twin({ vault: twin.name })
					: value
						? m.short_form_leads({ shortForm: value.toLowerCase() })
						: m.short_form_why()
			}
		>
			<GroupedInput
				id="vault-short-form"
				value={value}
				onChange={onChange}
				format={asShortForm}
				autoCapitalize="characters"
				autoCorrect="off"
				spellCheck={false}
				className="w-24 tracking-caps"
			/>
		</Field>
	);
}

/** Behind the name of its Vault. */
export function ShortForm({
	children,
	isFound = false,
	className,
}: {
	children: string;
	/** Somebody has typed it. */
	isFound?: boolean;
	className?: string;
}) {
	const { m } = useI18n();
	return (
		<span
			title={m.short_form_for_search()}
			data-testid="short-form"
			className={cn(
				"ml-2 font-medium text-ink-quiet text-tiny tracking-caps",
				isFound && "font-semibold text-ink",
				className,
			)}
		>
			{children}
		</span>
	);
}
