import { useI18n } from "@bittery/i18n/react";
import { Field, SecretInput } from "@bittery/ui";
import type { ReactNode } from "react";

/**
 * A field for the master password in an open setting. Whoever sits here has to type it, so the browser does
 * not fill it in as it does on the page to unlock.
 */
export function MasterPasswordField({
	id,
	label,
	value,
	onChange,
	isFirst = false,
	hint,
	error,
}: {
	id: string;
	label?: string;
	value: string;
	onChange: (value: string) => void;
	/** The card begins here. */
	isFirst?: boolean;
	hint?: ReactNode;
	error?: string;
}) {
	const { m } = useI18n();
	return (
		<Field label={label ?? m.master_password()} hint={hint} error={error}>
			<SecretInput
				id={id}
				data-first-focus={isFirst || undefined}
				value={value}
				onValueChange={onChange}
			/>
		</Field>
	);
}
