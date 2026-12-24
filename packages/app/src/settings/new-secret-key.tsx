import { useRuntimeAccountIdentity } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, QuestionPoints } from "@bittery/ui";
import {
	IconCircleCheck,
	IconDownload,
	IconFileText,
	IconLaptop,
} from "@bittery/ui/icons";
import { useState } from "react";
import { areLastCharacters, LastCharactersField } from "../kit/last-characters";
import { useSaveKit } from "../kit/use-save-kit";
import { useAttempt } from "../outside/use-attempt";
import { deviceNames, useOtherDevices } from "./devices";
import { KitKeys, KitStep } from "./kit-step";
import { NewKit, NoAnswer, PasswordForNewSheet } from "./new-kit";
import {
	SettingEnd,
	SettingForm,
	SettingText,
	settingStack,
} from "./setting-row";
import { type NewSheet, useSettings } from "./settings-context";
import { useCredentials } from "./use-credentials";

/**
 * A new Secret Key signs every other device out. The old one counts until the person has the new sheet,
 * so nobody locks themselves out. It ends the Recovery Key too, so a whole new kit follows at once.
 */
export function NewSecretKey({ onCancel }: { onCancel: () => void }) {
	const { turnTo } = useSettings();
	const [sheet, setSheet] = useState<NewSheet | null>(null);
	const [step, setStep] = useState<"sheet" | "check">("sheet");
	const [next, setNext] = useState<{
		sheet?: NewSheet;
		lastCharacters: string;
	} | null>(null);

	if (next) return <NewKit {...next} onCancel={onCancel} />;
	if (!sheet)
		return (
			<PasswordForNewSheet
				kind="secretKey"
				onReady={(ready) => {
					setSheet(ready);
					turnTo("secretKeySheet");
				}}
				onCancel={onCancel}
			>
				<Consequences />
			</PasswordForNewSheet>
		);
	if (step === "sheet")
		return (
			<SheetToSave
				sheet={sheet}
				onSaved={() => {
					setStep("check");
					turnTo("secretKeyCheck");
				}}
				onCancel={onCancel}
			/>
		);
	return (
		<Switch
			sheet={sheet}
			onBack={() => {
				setStep("sheet");
				turnTo("secretKeySheet");
			}}
			onSwitched={(following) => {
				setSheet(null);
				setNext(following);
				turnTo("sheet");
			}}
		/>
	);
}

function Consequences() {
	const { m } = useI18n();
	const others = useOtherDevices();
	return (
		<>
			<SettingText>
				<b>{m.secret_key_new()}</b> {m.secret_key_new_text()}
			</SettingText>
			<div className="mt-1 mb-2">
				<QuestionPoints
					points={[
						...(others.length > 0
							? [
									{
										sign: <IconLaptop />,
										title:
											others.length === 1
												? m.secret_key_devices_one({
														devices: deviceNames(others),
													})
												: m.secret_key_devices({
														devices: deviceNames(others),
													}),
										text: m.secret_key_devices_text(),
									},
								]
							: []),
						{
							sign: <IconFileText />,
							title: m.secret_key_old_kit(),
							text: m.secret_key_old_kit_text(),
						},
						{
							sign: <IconCircleCheck />,
							title: m.secret_key_stays(),
							text: m.secret_key_stays_text(),
						},
					]}
				/>
			</div>
		</>
	);
}

function SheetToSave({
	sheet: { kit },
	onSaved,
	onCancel,
}: {
	sheet: NewSheet;
	onSaved: () => void;
	onCancel: () => void;
}) {
	const { m } = useI18n();
	const saveKit = useSaveKit();
	const me = useRuntimeAccountIdentity();
	const saving = useAttempt();
	return (
		<div className={settingStack} data-testid="new-secret-key">
			<SettingText>
				<b>{m.secret_key_save_first()}</b> {m.secret_key_save_first_text()}
			</SettingText>
			<KitKeys kit={kit} />
			<SettingEnd>
				<Button
					onClick={onCancel}
					disabled={saving.isRunning}
					className="phone:hidden"
				>
					{m.cancel()}
				</Button>
				<Button
					variant="main"
					data-first-focus
					data-testid="kit-download"
					busy={saving.isRunning && m.kit_download_busy()}
					onClick={() =>
						saving.run(async () => {
							if (await saveKit(kit, me?.name ?? kit.email)) onSaved();
						})
					}
				>
					<IconDownload />
					{m.kit_download()}
				</Button>
			</SettingEnd>
		</div>
	);
}

function Switch({
	sheet: { kit, masterPassword },
	onBack,
	onSwitched,
}: {
	sheet: NewSheet;
	onBack: () => void;
	onSwitched: (following: { sheet?: NewSheet; lastCharacters: string }) => void;
}) {
	const { m } = useI18n();
	const { turnTo } = useSettings();
	const { change, prepareKit } = useCredentials();
	const switching = useAttempt();
	const [typed, setTyped] = useState("");
	const [error, setError] = useState<string>();
	const [isUnknown, setIsUnknown] = useState(false);

	const makeItCount = () =>
		switching.run(async () => {
			if (!areLastCharacters(typed, kit.secretKey ?? "")) {
				setError(m.secret_key_check_wrong());
				return document.getElementById("last-characters")?.focus();
			}
			const outcome = await change(
				masterPassword,
				{ type: "secretKey" },
				m.secret_key_refused(),
			);
			if (outcome.type === "unknown") {
				setIsUnknown(true);
				return turnTo("noAnswer");
			}
			if (outcome.type === "refused" || outcome.type === "wrongPassword") {
				setIsUnknown(false);
				setError(
					outcome.type === "refused"
						? outcome.text
						: m.error_master_password_wrong(),
				);
				return turnTo("secretKeyCheck");
			}
			if (outcome.type === "locked") return;
			// Without the new sheet its card asks for the master password once more.
			const following = await prepareKit(masterPassword, "recoveryKey").then(
				(kit) => ({ kit, masterPassword }),
				() => undefined,
			);
			onSwitched({ sheet: following, lastCharacters: typed });
		});

	if (isUnknown)
		return (
			<NoAnswer
				text={m.secret_key_unknown_text()}
				busy={switching.isRunning}
				onAsk={makeItCount}
			/>
		);
	return (
		<SettingForm onSubmit={makeItCount} data-testid="secret-key-check-form">
			<KitStep lead={m.secret_key_check()} text={m.secret_key_check_text()}>
				<LastCharactersField
					value={typed}
					onChange={(next) => {
						setError(undefined);
						setTyped(next);
					}}
					error={error}
				/>
			</KitStep>
			<SettingEnd className="phone:flex-col-reverse phone:*:w-full phone:*:flex-none">
				<Button onClick={onBack} disabled={switching.isRunning}>
					{m.ui_back()}
				</Button>
				<Button
					type="submit"
					variant="main"
					busy={switching.isRunning && m.secret_key_switch_busy()}
				>
					{m.secret_key_switch()}
				</Button>
			</SettingEnd>
		</SettingForm>
	);
}
