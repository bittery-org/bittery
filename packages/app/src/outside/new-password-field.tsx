import { useI18n } from "@bittery/i18n/react";
import { Field, SecretInput } from "@bittery/ui";
import { useRatePassword } from "../security/password-rating";

export const SHORTEST_PASSWORD = 8;

/** How good a new password is, while somebody writes it. `atFirst` stands there before that. */
export function usePasswordHint(value: string, atFirst: string): string {
	const { m } = useI18n();
	const rate = useRatePassword();
	if (value === "") return atFirst;
	const missing = SHORTEST_PASSWORD - value.length;
	if (missing > 0) return m.password_strength_missing({ count: missing });
	switch (rate?.(value)) {
		case "weak":
			return m.password_strength_weak();
		case "fair":
			return m.password_strength_fair();
		case "strong":
			return m.password_strength_strong();
		default:
			return " ";
	}
}

/** A new master password on a page before the app. */
export function NewPasswordField({
	value,
	onChange,
	error,
	autoFocus,
}: {
	value: string;
	onChange: (value: string) => void;
	error?: string;
	autoFocus?: boolean;
}) {
	const { m } = useI18n();
	const hint = usePasswordHint(value, m.password_strength_least());
	return (
		<Field
			label={m.master_password()}
			hint={<span data-testid="password-strength">{hint}</span>}
			error={error}
			isTall
		>
			<SecretInput
				id="password"
				autoComplete="new-password"
				autoFocus={autoFocus}
				value={value}
				onValueChange={onChange}
			/>
		</Field>
	);
}
