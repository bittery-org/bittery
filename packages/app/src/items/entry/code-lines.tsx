import { useI18n } from "@bittery/i18n/react";
import type { TotpAlgorithm, TotpDigits } from "@bittery/shared/types";
import { Field, Input, SecretInput, Segmented } from "@bittery/ui";
import { OptionalLineOf, TextLine, useProblem, useText } from "./lines";
import { useEntry } from "./use-entry-form";

/** One-time codes without a login. */
export function AuthenticatorLines() {
	const { m } = useI18n();
	return (
		<>
			<CodeKeyLine />
			<TextLine
				name="totpAccountName"
				label={m.item_value_account()}
				placeholder={m.form_or_email()}
				autoCapitalize="off"
			/>
			<OptionalLineOf line="totpIssuer" label={m.item_value_issuer()}>
				<Input {...useText("totpIssuer")} />
			</OptionalLineOf>
			<CodeSettingsLine />
		</>
	);
}

/**
 * The key for one-time codes. A link for an authenticator can be pasted here too, and fills in
 * everything it knows.
 */
export function CodeKeyLine({ isOptional = false }: { isOptional?: boolean }) {
	const { m } = useI18n();
	const { start } = useEntry();
	const text = useText("totpSecret");
	const error = useProblem("totpSecret");
	// A key that is there already is a secret. Whoever writes one down wants to see it.
	const isStored = start.text.totpSecret !== "";
	const field = {
		label: isOptional ? m.form_code_key() : m.form_key(),
		hint: isStored && isOptional ? undefined : m.form_key_hint(),
		error,
		children: isStored ? (
			<SecretInput {...text} />
		) : (
			<Input
				{...text}
				autoCapitalize="characters"
				className="font-mono text-small phone:text-row"
			/>
		),
	};
	return isOptional ? (
		<OptionalLineOf line="totpSecret" {...field} />
	) : (
		<Field {...field} />
	);
}

const ALGORITHMS: readonly TotpAlgorithm[] = ["SHA1", "SHA256", "SHA512"];
const LENGTHS: readonly TotpDigits[] = [6, 7, 8];

/** For the few services whose codes are not like all the others. */
export function CodeSettingsLine() {
	const { m } = useI18n();
	const { draft, change } = useEntry();
	const { code, text } = draft;
	if (draft.category === "login" && text.totpSecret === "") return null;
	const set = (part: Partial<typeof code>) =>
		change((now) => ({ ...now, code: { ...now.code, ...part } }));
	return (
		<OptionalLineOf line="codeSettings" label={m.form_code_kind()} isGroup>
			<div className="grid min-w-0 flex-1 justify-items-start gap-2 phone:justify-items-stretch">
				<Segmented
					label={m.form_code_digits_label()}
					value={code.digits}
					onChange={(digits) => set({ digits })}
					options={LENGTHS.map((value) => ({
						value,
						label: m.form_code_digits({ count: value }),
					}))}
				/>
				<Segmented
					label={m.form_code_algorithm()}
					value={code.algorithm}
					onChange={(algorithm) => set({ algorithm })}
					options={ALGORITHMS.map((value) => ({ value, label: value }))}
				/>
				<div className="flex items-center gap-2 pl-inset text-ink-soft text-small phone:pl-0">
					{m.form_code_period()}
					<Input
						aria-label={m.form_code_period()}
						type="number"
						min={15}
						max={120}
						value={code.period}
						onValueChange={(value) =>
							Number(value) > 0 && set({ period: Number(value) })
						}
						className="w-18"
					/>
				</div>
			</div>
		</OptionalLineOf>
	);
}
