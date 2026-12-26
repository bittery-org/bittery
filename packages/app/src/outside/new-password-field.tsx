import { useI18n } from "@bittery/i18n/react";
import type { ratePassword } from "@bittery/shared/password-analysis";
import { Button, Field, SecretInput } from "@bittery/ui";
import { type ReactNode, useEffect, useState } from "react";
import {
	OutsideForm,
	OutsidePage,
	QuietLinks,
	quietLink,
} from "./outside-page";

export const SHORTEST_PASSWORD = 8;

/** How good a new password is, while somebody writes it. `atFirst` stands there before that. */
export function usePasswordHint(value: string, atFirst: string): string {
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

/** A page before the app that asks for nothing but a new master password. `head` says what for. */
export function NewPasswordStep({
	head,
	testId,
	onDone,
	onBack,
}: {
	head: ReactNode;
	testId: string;
	onDone: (masterPassword: string) => void;
	onBack: () => void;
}) {
	const { m } = useI18n();
	const [password, setPassword] = useState("");
	const [error, setError] = useState<string>();
	return (
		<OutsidePage>
			{head}
			<OutsideForm
				testId={testId}
				onSubmit={() => {
					if (password.length >= SHORTEST_PASSWORD) return onDone(password);
					setError(m.master_password_too_short());
					document.getElementById("password")?.focus();
				}}
			>
				<NewPasswordField
					autoFocus
					value={password}
					onChange={(next) => {
						setError(undefined);
						setPassword(next);
					}}
					error={error}
				/>
				<Button type="submit" variant="main" size="wide">
					{m.outside_continue()}
				</Button>
			</OutsideForm>
			<QuietLinks>
				<button type="button" onClick={onBack} className={quietLink}>
					{m.ui_back()}
				</button>
			</QuietLinks>
		</OutsidePage>
	);
}
