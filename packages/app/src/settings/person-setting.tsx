import { errorText } from "@bittery/client-runtime/presentation";
import {
	useRuntimeAccountIdentity,
	useRuntimeClient,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import {
	Avatar,
	Button,
	DigitsInput,
	Field,
	Input,
	Question,
	Row,
	Still,
} from "@bittery/ui";
import { IconChevronDown, IconGlobe } from "@bittery/ui/icons";
import { useState } from "react";
import { useToast } from "../frame/messages";
import { useItems } from "../items/items-provider";
import { serverLabel } from "../local-server";
import { isEmail } from "../outside/email";
import { useAttempt } from "../outside/use-attempt";
import { useIsTravelling } from "./journey-first";
import { MasterPasswordField } from "./master-password-field";
import { SettingEnd, SettingForm, SettingText } from "./setting-row";
import { useSettings } from "./settings-context";
import { isWrongPassword, useCredentials } from "./use-credentials";

/** The person whose settings these are, on top of the page. */
export function PersonSetting() {
	const { m } = useI18n();
	const { openId, open, close } = useSettings();
	const me = useRuntimeAccountIdentity();
	const isOpen = openId === "person";
	const name = me?.name || m.nav_user_default_name();
	return (
		<Row
			id="person"
			look="person"
			testId="setting-person"
			picture={
				<Avatar name={name} className={isOpen ? undefined : "text-lead"} />
			}
			title={
				<span className="font-semibold text-title leading-7 tracking-title">
					{name}
				</span>
			}
			detail={
				<>
					{me?.email}
					{me && (
						<span className="ml-3.5 inline-flex items-center gap-1.5 align-top phone:ml-0 phone:flex">
							<IconGlobe className="size-3.5" />
							{serverLabel(me.serverUrl)}
						</span>
					)}
				</>
			}
			actions={
				<>
					<span className="font-medium text-ink-soft phone:hidden">
						{m.setting_edit()}
					</span>
					<IconChevronDown className="size-3.5" />
				</>
			}
			onOpen={() => open("person")}
			card={
				isOpen && me
					? {
							content: <PersonForm name={me.name} email={me.email} />,
							onClose: close,
							testId: "setting-card",
						}
					: null
			}
		/>
	);
}

type Problem = Partial<Record<"name" | "email" | "password" | "code", string>>;

function PersonForm({ name, email }: { name: string; email: string }) {
	const { m } = useI18n();
	const toast = useToast();
	const runtime = useRuntimeClient();
	const { accountId } = useItems();
	const { close, finish, turnTo, openNewSheet } = useSettings();
	const { change, prepareKit } = useCredentials();
	const isTravelling = useIsTravelling();
	const [newName, setNewName] = useState(name);
	const [newEmail, setNewEmail] = useState(email);
	const [masterPassword, setMasterPassword] = useState("");
	/** It is on its way to the new address. */
	const [isCodeSent, setIsCodeSent] = useState(false);
	const [code, setCode] = useState("");
	/** Without mail nobody proves the new address, so the person looks at it once more. */
	const [isAsking, setIsAsking] = useState(false);
	const [problem, setProblem] = useState<Problem>({});
	const saving = useAttempt();

	const address = newEmail.trim().toLowerCase();
	const isNewEmail = address !== email.toLowerCase();

	const fail = (next: Problem) => {
		setProblem(next);
		const [field] = Object.keys(next);
		document.getElementById(`setting-${field}`)?.focus();
	};
	const backToForm = () => {
		setIsCodeSent(false);
		setCode("");
		setProblem({});
		turnTo(undefined);
	};
	const saveName = async (): Promise<boolean> => {
		const written = newName.trim();
		if (written === name) return true;
		try {
			await runtime.changeName({ accountId: accountId ?? "", name: written });
			return true;
		} catch (error) {
			fail({ name: errorText(error) });
			return false;
		}
	};
	const changeEmail = async (withCode: string | null) => {
		const outcome = await change(
			masterPassword,
			{ type: "email", newEmail: address, code: withCode },
			withCode === null ? m.email_refused() : m.recover_code_wrong(),
		);
		const here = withCode === null ? "email" : "code";
		if (outcome.type === "unknown")
			return fail({ [here]: m.email_unknown({ email: address }) });
		if (outcome.type === "wrongPassword") {
			// Its field stands in the step before.
			backToForm();
			return fail({ password: m.error_master_password_wrong() });
		}
		if (outcome.type === "refused") return fail({ [here]: outcome.text });
		if (outcome.type === "locked") return;
		toast(m.email_changed({ email: address }));
		try {
			const kit = await prepareKit(masterPassword, "recoveryKey");
			openNewSheet({ kit, masterPassword });
		} catch {
			toast.warning(m.kit_is_due());
			openNewSheet(null);
		}
	};
	const save = () =>
		saving.run(async () => {
			if (isCodeSent) return changeEmail(code);
			if (newName.trim() === "") return fail({ name: m.sign_up_name_title() });
			if (isNewEmail && !isEmail(address))
				return fail({ email: m.sign_in_email_invalid() });
			if (isNewEmail && masterPassword === "")
				return fail({ password: m.master_password_missing() });
			if (!(await saveName())) return;
			if (!isNewEmail) {
				finish();
				return void toast(m.saved());
			}
			try {
				const needsCode = await runtime.prepareEmailChange({
					accountId: accountId ?? "",
					currentMasterPassword: masterPassword,
					newEmail: address,
				});
				if (!needsCode) return setIsAsking(true);
				setIsCodeSent(true);
				turnTo("code");
			} catch (error) {
				fail(
					isWrongPassword(error)
						? { password: m.error_master_password_wrong() }
						: { email: errorText(error, m.email_refused()) },
				);
			}
		});

	if (isCodeSent)
		return (
			<SettingForm
				onSubmit={save}
				lost={m.sign_in_email()}
				data-testid="email-code-form"
			>
				<SettingText>
					<b>{m.recover_code_title()}.</b>{" "}
					{m.recover_code_text({ email: address })}
				</SettingText>
				<Field label={m.email_code()} error={problem.code}>
					<div data-testid="code-input">
						<Still isStill={saving.isRunning}>
							<DigitsInput
								label={m.email_code()}
								value={code}
								isInvalid={problem.code !== undefined}
								onChange={(next) => {
									setProblem({});
									setCode(next);
								}}
							/>
						</Still>
					</div>
				</Field>
				<SettingEnd>
					<Button
						onClick={backToForm}
						disabled={saving.isRunning}
						className="phone:hidden"
					>
						{m.ui_back()}
					</Button>
					<Button
						type="submit"
						variant="main"
						disabled={code.length !== 6}
						busy={saving.isRunning && m.saving()}
					>
						{m.email_change()}
					</Button>
				</SettingEnd>
			</SettingForm>
		);
	return (
		<SettingForm
			onSubmit={save}
			lost={
				(newName !== name && m.sign_up_name()) ||
				(isNewEmail && m.sign_in_email())
			}
			data-testid="person-form"
		>
			<Still isStill={saving.isRunning}>
				<Field label={m.sign_up_name()} error={problem.name}>
					<Input
						id="setting-name"
						data-first-focus
						autoComplete="name"
						maxLength={100}
						value={newName}
						onValueChange={(next) => {
							setProblem({});
							setNewName(next);
						}}
					/>
				</Field>
				<Field
					label={m.sign_in_email()}
					hint={isTravelling ? m.travel_first_email() : m.sign_up_email_hint()}
					error={problem.email}
				>
					<Input
						id="setting-email"
						disabled={isTravelling}
						type="email"
						autoComplete="email"
						autoCapitalize="off"
						value={newEmail}
						onValueChange={(next) => {
							setProblem({});
							setNewEmail(next);
						}}
					/>
				</Field>
				{isNewEmail && (
					<>
						<MasterPasswordField
							id="setting-password"
							value={masterPassword}
							onChange={(next) => {
								setProblem({});
								setMasterPassword(next);
							}}
							error={problem.password}
						/>
						<SettingText>{m.setting_kit_ends()}</SettingText>
					</>
				)}
			</Still>
			<SettingEnd>
				<Button
					onClick={close}
					disabled={saving.isRunning}
					className="phone:hidden"
				>
					{m.cancel()}
				</Button>
				<Button
					type="submit"
					variant="main"
					busy={saving.isRunning && m.saving()}
				>
					{m.save()}
				</Button>
			</SettingEnd>
			<Question
				open={isAsking}
				onOpenChange={setIsAsking}
				testId="email-question"
				title={m.email_question({ email: address })}
				description={m.email_question_text()}
				cancelLabel={m.cancel()}
				confirmLabel={m.email_change()}
				onConfirm={() => void saving.run(() => changeEmail(null))}
			/>
		</SettingForm>
	);
}
