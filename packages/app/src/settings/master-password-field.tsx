import { useI18n } from "@bittery/i18n/react";
import { Field, SecretInput } from "@bittery/ui";
import type { ReactNode } from "react";

/** A field for the master password in an open setting. */
export function MasterPasswordField({
	id,
	label,
	value,
	onChange,
	isNew = false,
	isFirst = false,
	hint,
	error,
}: {
	id: string;
	label?: string;
	value: string;
	onChange: (value: string) => void;
	isNew?: boolean;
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
				autoComplete={isNew ? "new-password" : "current-password"}
				value={value}
				onValueChange={onChange}
			/>
		</Field>
	);
}
