import { useI18n } from "@bittery/i18n/react";
import { Button, KeyField, Question } from "@bittery/ui";
import { useState } from "react";
import {
	hasOnlyKeySigns,
	isComplete,
	type KeyKind,
	RECOVERY_KEY,
	SECRET_KEY,
} from "./keys";
import { OutsideForm, QuietLinks, quietLink } from "./outside-page";

/** Asks for a key of the Emergency Kit. The way on opens once it is complete. */
export function KeyForm({
	kind,
	value,
	onChange,
	hint,
	error,
	onDone,
	onBack,
}: {
	kind: KeyKind;
	value: string;
	onChange: (value: string) => void;
	/** What helps to find the right sheet. */
	hint?: string;
	error?: string;
	onDone: () => void;
	onBack: () => void;
}) {
	const { m } = useI18n();
	const [isMissing, setIsMissing] = useState(false);
	const [isMistyped, setIsMistyped] = useState(false);
	const isSecretKey = kind === SECRET_KEY;
	const other = isSecretKey ? RECOVERY_KEY : SECRET_KEY;
	const problem = value.startsWith(other.prefix)
		? isSecretKey
			? m.sign_in_key_other()
			: m.recover_key_other()
		: isMistyped
			? m.key_mistyped()
			: error;
	return (
		<>
			<OutsideForm
				testId="key-form"
				onSubmit={() => {
					if (!isComplete(value, kind)) return;
					if (hasOnlyKeySigns(value, kind)) onDone();
					else setIsMistyped(true);
				}}
			>
				<KeyField
					id={isSecretKey ? "secretKey" : "recoveryKey"}
					autoFocus
					isTall
					label={isSecretKey ? m.kit_secret_key() : m.kit_recovery_key()}
					prefix={kind.prefix}
					groups={kind.groups}
					hint={hint}
					value={value}
					onChange={(next) => {
						setIsMistyped(false);
						onChange(next);
					}}
					error={problem}
				/>
				<Button
					type="submit"
					variant="main"
					size="wide"
					disabled={!isComplete(value, kind)}
				>
					{m.outside_continue()}
				</Button>
			</OutsideForm>
			<QuietLinks>
				<button
					type="button"
					onClick={() => setIsMissing(true)}
					className={quietLink}
				>
					{m.kit_missing()}
				</button>
				<button type="button" onClick={onBack} className={quietLink}>
					{m.ui_back()}
				</button>
			</QuietLinks>
			<Question
				open={isMissing}
				onOpenChange={setIsMissing}
				title={m.kit_missing_title()}
				description={
					isSecretKey ? m.kit_missing_sign_in() : m.kit_missing_recover()
				}
				confirmLabel={m.understood()}
				onConfirm={() => {}}
			/>
		</>
	);
}
