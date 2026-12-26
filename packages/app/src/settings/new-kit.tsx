import { errorText } from "@bittery/client-runtime/presentation";
import { useRuntimeAccountIdentity } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, Problem } from "@bittery/ui";
import { IconDownload, IconOffline, IconRefresh } from "@bittery/ui/icons";
import { type ReactNode, useState } from "react";
import { useToast } from "../frame/messages";
import { useItems } from "../items/items-provider";
import { useCheckKit } from "../kit/use-check-kit";
import { useSaveKit } from "../kit/use-save-kit";
import { useAttempt } from "../outside/use-attempt";
import { CheckKit } from "./check-kit";
import { KitKeys } from "./kit-step";
import { MasterPasswordField } from "./master-password-field";
import {
	SettingEnd,
	SettingForm,
	SettingText,
	settingStack,
} from "./setting-row";
import { type NewSheet, useSettings } from "./settings-context";
import { isWrongPassword, useCredentials } from "./use-credentials";

/** A new sheet with a new Recovery Key. The Secret Key stays, and so does every other device. */
export function NewKit({
	sheet: readySheet,
	lastCharacters,
	onCancel,
}: {
	/** The person has given the master password already, for what made the new sheet necessary. */
	sheet?: NewSheet;
	/** They have also looked at the Secret Key on a sheet a moment ago. */
	lastCharacters?: string;
	onCancel: () => void;
}) {
	const { m } = useI18n();
	const toast = useToast();
	const { turnTo, finish } = useSettings();
	const checkKit = useCheckKit();
	const { accountId } = useItems();
	const [sheet, setSheet] = useState(readySheet);
	const [counts, setCounts] = useState(false);

	if (!sheet)
		return (
			<PasswordForNewSheet
				kind="recoveryKey"
				onReady={(next) => {
					setSheet(next);
					turnTo("sheet");
				}}
				onCancel={onCancel}
			>
				<SettingText>
					<b>{m.kit_new()}</b> {m.kit_new_text()}
				</SettingText>
			</PasswordForNewSheet>
		);
	if (counts) return <CheckKit isNew onDone={finish} />;
	return (
		<SaveSheet
			sheet={sheet}
			onCounts={() => {
				if (!lastCharacters) {
					setCounts(true);
					return turnTo("check");
				}
				// Nobody has to type the same characters twice.
				void checkKit(accountId ?? "", lastCharacters).catch(() => undefined);
				finish();
				toast(m.secret_key_done());
			}}
		/>
	);
}

/** Core makes the new key once the master password is right. */
export function PasswordForNewSheet({
	kind,
	onReady,
	onCancel,
	children,
}: {
	kind: "recoveryKey" | "secretKey";
	onReady: (sheet: NewSheet) => void;
	onCancel: () => void;
	/** What the new key means. */
	children: ReactNode;
}) {
	const { m } = useI18n();
	const { prepareKit } = useCredentials();
	const [masterPassword, setMasterPassword] = useState("");
	const [error, setError] = useState<string>();
	const preparing = useAttempt();
	const prepare = () =>
		preparing.run(async () => {
			try {
				if (masterPassword === "") throw null;
				onReady({
					kit: await prepareKit(masterPassword, kind),
					masterPassword,
				});
			} catch (cause) {
				setError(
					cause === null
						? m.master_password_missing()
						: isWrongPassword(cause)
							? m.error_master_password_wrong()
							: errorText(cause),
				);
				document.getElementById("kit-password")?.focus();
			}
		});
	return (
		<SettingForm onSubmit={prepare} data-testid="kit-password-form">
			{children}
			<MasterPasswordField
				id="kit-password"
				isFirst
				value={masterPassword}
				onChange={(next) => {
					setError(undefined);
					setMasterPassword(next);
				}}
				error={error}
			/>
			<SettingEnd>
				<Button
					onClick={onCancel}
					disabled={preparing.isRunning}
					className="phone:hidden"
				>
					{m.cancel()}
				</Button>
				<Button
					type="submit"
					variant="main"
					busy={preparing.isRunning && m.kit_new_busy()}
				>
					{kind === "recoveryKey" ? m.kit_new_action() : m.outside_continue()}
				</Button>
			</SettingEnd>
		</SettingForm>
	);
}

/** First the file, then the change: so nobody is left with a key that they do not have. */
function SaveSheet({
	sheet: { kit, masterPassword },
	onCounts,
}: {
	sheet: NewSheet;
	onCounts: () => void;
}) {
	const { m } = useI18n();
	const saveKit = useSaveKit();
	const { change } = useCredentials();
	const me = useRuntimeAccountIdentity();
	const saving = useAttempt();
	const [isSaved, setIsSaved] = useState(false);
	const [problem, setProblem] = useState<"unknown" | string | null>(null);

	const makeItCount = async () => {
		setProblem(null);
		const outcome = await change(
			masterPassword,
			{ type: "recoveryKey" },
			m.kit_not_changed(),
		);
		if (outcome.type === "changed") onCounts();
		else if (outcome.type === "unknown") setProblem("unknown");
		else if (outcome.type === "refused") setProblem(outcome.text);
		else setProblem(m.kit_not_changed());
	};
	const save = () =>
		saving.run(async () => {
			if (!isSaved && !(await saveKit(kit, me?.name ?? kit.email))) return;
			setIsSaved(true);
			await makeItCount();
		});

	if (problem === "unknown")
		return (
			<NoAnswer
				text={m.kit_unknown_text()}
				busy={saving.isRunning}
				onAsk={save}
			/>
		);
	return (
		<div className={settingStack} data-testid="new-kit">
			<SettingText>
				<b>{m.kit_title_new()}.</b> {m.kit_shown_once()}
			</SettingText>
			<KitKeys kit={kit} />
			{problem && (
				<p role="alert" className="text-danger-ink text-small">
					{m.kit_does_not_count()} {problem}
				</p>
			)}
			<SettingEnd>
				<Button
					variant="main"
					data-first-focus
					data-testid="kit-download"
					busy={saving.isRunning && m.kit_download_busy()}
					onClick={save}
				>
					{isSaved ? <IconRefresh /> : <IconDownload />}
					{isSaved ? m.outside_silent_retry() : m.kit_download()}
				</Button>
			</SettingEnd>
		</div>
	);
}

/** The change may have arrived. Sending it again finds out, and does no harm if it has. */
export function NoAnswer({
	text,
	busy,
	onAsk,
}: {
	text: string;
	busy: boolean;
	onAsk: () => void;
}) {
	const { m } = useI18n();
	return (
		<div className="pb-1" data-testid="kit-no-answer">
			<Problem
				sign={<IconOffline />}
				title={m.kit_unknown_title()}
				actions={
					<Button
						variant="main"
						data-first-focus
						busy={busy && m.kit_unknown_busy()}
						onClick={onAsk}
					>
						<IconRefresh />
						{m.kit_unknown_ask()}
					</Button>
				}
			>
				{text}
			</Problem>
		</div>
	);
}
