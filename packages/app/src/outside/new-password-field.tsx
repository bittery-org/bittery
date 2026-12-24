import { useI18n } from "@bittery/i18n/react";
import type { ratePassword } from "@bittery/shared/password-analysis";
import { Field, SecretInput } from "@bittery/ui";
import { useEffect, useState } from "react";

export const SHORTEST_PASSWORD = 8;

/** A new master password. It says how good it is while somebody writes. */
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
	const [rate, setRate] = useState<typeof ratePassword>();
	useEffect(() => {
		let isShown = true;
		// What guesses passwords is large, so it only comes to the pages that ask for a new one.
		void import("@bittery/shared/password-analysis").then(
			({ ratePassword }) => isShown && setRate(() => ratePassword),
			() => {},
		);
		return () => {
			isShown = false;
		};
	}, []);

	const hint = () => {
		if (value === "") return m.password_strength_least();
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
	};

	return (
		<Field
			label={m.master_password()}
			hint={<span data-testid="password-strength">{hint()}</span>}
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
