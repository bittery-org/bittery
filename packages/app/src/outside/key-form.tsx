import { useI18n } from "@bittery/i18n/react";
import { Button, cn, KeyField, Question } from "@bittery/ui";
import { IconCamera, IconFileUp } from "@bittery/ui/icons";
import { Link } from "@tanstack/react-router";
import { type DragEvent, useRef, useState } from "react";
import { flushSync } from "react-dom";
import {
	hasOnlyKeySigns,
	isComplete,
	type KeyKind,
	RECOVERY_KEY,
	SECRET_KEY,
} from "../kit/keys";
import { useKitReader } from "../kit/use-kit-reader";
import { OutsideForm, QuietLinks, quietLink, SmallPrint } from "./outside-page";

/**
 * Asks for a key of the Emergency Kit: typed, from its file or with the camera. The way on opens once it
 * is complete.
 */
export function KeyForm({
	kind,
	email,
	value,
	onChange,
	hint,
	error,
	busy,
	onDone,
	onBack,
}: {
	kind: KeyKind;
	/** The address that somebody signs in with. A kit for another one is not used without a question. */
	email: string;
	value: string;
	onChange: (value: string) => void;
	/** What helps to find the right sheet. */
	hint?: string;
	error?: string;
	busy?: string | false;
	onDone: () => void;
	onBack: () => void;
}) {
	const { m } = useI18n();
	const [isMissing, setIsMissing] = useState(false);
	const [isMistyped, setIsMistyped] = useState(false);
	const [readProblem, setReadProblem] = useState<string>();
	const [isOver, setIsOver] = useState(false);
	const next = useRef<HTMLButtonElement>(null);
	const isSecretKey = kind === SECRET_KEY;
	const change = (value: string) => {
		setIsMistyped(false);
		setReadProblem(undefined);
		onChange(value);
	};
	const kit = useKitReader({
		asked: isSecretKey ? "secretKey" : "recoveryKey",
		email,
		onKey: (key) => {
			// The button takes the focus only once the key is complete, and after the camera has given it back.
			flushSync(() => change(key));
			requestAnimationFrame(() => next.current?.focus());
		},
		onProblem: setReadProblem,
	});
	const onDrag = (event: DragEvent) => {
		event.preventDefault();
		setIsOver(event.type === "dragover");
		const file = event.type === "drop" && event.dataTransfer.files[0];
		if (file) kit.readFile(file);
	};
	const other = isSecretKey ? RECOVERY_KEY : SECRET_KEY;
	const problem = value.startsWith(other.prefix)
		? isSecretKey
			? m.sign_in_key_other()
			: m.recover_key_other()
		: isMistyped
			? m.key_mistyped()
			: (readProblem ?? error);
	return (
		// biome-ignore lint/a11y/noStaticElementInteractions: whoever cannot drag has the button for the file
		<div onDragOver={onDrag} onDragLeave={onDrag} onDrop={onDrag}>
			{value === "" && (
				<div className="hidden phone:block">
					<Button variant="main" size="wide" onClick={kit.scan}>
						<IconCamera />
						{m.kit_scan_sheet()}
					</Button>
					<p className="py-2.5 text-center text-ink-quiet text-small">
						{m.outside_or()}
					</p>
				</div>
			)}
			<OutsideForm
				testId="key-form"
				onSubmit={() => {
					if (!isComplete(value, kind)) return;
					if (hasOnlyKeySigns(value, kind)) onDone();
					else setIsMistyped(true);
				}}
			>
				<div className={cn("rounded-in", isOver && "shadow-ring")}>
					<KeyField
						id={isSecretKey ? "secretKey" : "recoveryKey"}
						autoFocus
						isTall
						label={isSecretKey ? m.kit_secret_key() : m.kit_recovery_key()}
						prefix={kind.prefix}
						groups={kind.groups}
						hint={hint}
						value={value}
						onChange={change}
						error={problem}
					/>
				</div>
				<div className="grid grid-cols-2 gap-2 phone:grid-cols-1">
					<Button
						onClick={kit.chooseFile}
						busy={kit.isReading && m.kit_read_busy()}
						className="h-10"
					>
						<IconFileUp />
						{m.kit_open_file()}
					</Button>
					<Button
						onClick={kit.scan}
						className={cn("h-10", value === "" && "phone:hidden")}
					>
						<IconCamera />
						{m.kit_scan()}
					</Button>
				</div>
				<Button
					ref={next}
					type="submit"
					variant="main"
					size="wide"
					busy={busy}
					disabled={!isComplete(value, kind)}
				>
					{m.outside_continue()}
				</Button>
			</OutsideForm>
			<QuietLinks>
				{isSecretKey ? (
					// The Recovery Key alone is enough there.
					<Link to="/recover" className={quietLink}>
						{m.secret_key_lost()}
					</Link>
				) : (
					<button
						type="button"
						onClick={() => setIsMissing(true)}
						className={quietLink}
					>
						{m.kit_missing()}
					</button>
				)}
				<button type="button" onClick={onBack} className={quietLink}>
					{m.ui_back()}
				</button>
			</QuietLinks>
			{isSecretKey && <SmallPrint>{m.kit_missing_sign_in()}</SmallPrint>}
			<Question
				open={isMissing}
				onOpenChange={setIsMissing}
				title={m.kit_missing_title()}
				description={m.kit_missing_recover()}
				confirmLabel={m.understood()}
				onConfirm={() => {}}
			/>
			{kit.layers}
		</div>
	);
}
