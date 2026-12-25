import { useRuntimeCurrentUser } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, Still } from "@bittery/ui";
import { IconPasskey } from "@bittery/ui/icons";
import { useState } from "react";
import { useToast } from "../frame/messages";
import {
	SHORTEST_PASSWORD,
	usePasswordHint,
} from "../outside/new-password-field";
import { useAttempt } from "../outside/use-attempt";
import { JourneyFirst, useIsTravelling } from "./journey-first";
import { MasterPasswordField } from "./master-password-field";
import { isToday, monthOf } from "./setting-dates";
import {
	SettingEnd,
	SettingForm,
	SettingRow,
	SettingState,
	SettingText,
} from "./setting-row";
import { useSettings } from "./settings-context";
import { useCredentials } from "./use-credentials";

export function PasswordSetting() {
	const { m } = useI18n();
	const user = useRuntimeCurrentUser();
	const isTravelling = useIsTravelling();
	const changedAt =
		user.status === "ready" ? user.data.passwordChangedAt : undefined;
	return (
		<SettingRow
			id="password"
			sign={<IconPasskey />}
			name={m.master_password()}
			state={
				<SettingState isGood>
					{changedAt === undefined
						? m.password_no_need()
						: isToday(changedAt)
							? m.password_changed_today()
							: `${m.password_since({ month: monthOf(changedAt) })} ${m.password_no_need()}`}
				</SettingState>
			}
		>
			{isTravelling ? <JourneyFirst /> : <PasswordForm />}
		</SettingRow>
	);
}

function PasswordForm() {
	const { m } = useI18n();
	const toast = useToast();
	const { close, finish, openNewSheet } = useSettings();
	const { change, prepareKit } = useCredentials();
	const [current, setCurrent] = useState("");
	const [next, setNext] = useState("");
	const [again, setAgain] = useState("");
	const [problem, setProblem] = useState<
		Partial<Record<"current" | "next" | "again", string>>
	>({});
	const hint = usePasswordHint(next, m.password_new_hint());
	const changing = useAttempt();
	const fail = (which: "current" | "next" | "again", text: string) => {
		setProblem({ [which]: text });
		document.getElementById(`password-${which}`)?.focus();
	};
	const write = (set: (value: string) => void) => (value: string) => {
		setProblem({});
		set(value);
	};

	const save = () =>
		changing.run(async () => {
			if (current === "") return fail("current", m.password_current_missing());
			if (next.length < SHORTEST_PASSWORD)
				return fail("next", m.password_new_too_short());
			if (next !== again) return fail("again", m.password_not_the_same());
			const outcome = await change(
				current,
				{ type: "masterPassword", newMasterPassword: next },
				m.password_refused(),
			);
			if (outcome.type === "wrongPassword")
				return fail("current", m.error_master_password_wrong());
			if (outcome.type === "refused") return fail("next", outcome.text);
			if (outcome.type === "unknown") return fail("next", m.password_unknown());
			if (outcome.type === "locked") return;
			toast(m.password_changed());
			try {
				openNewSheet({
					kit: await prepareKit(next, "recoveryKey"),
					masterPassword: next,
				});
			} catch {
				// The row of the kit says that it is missing.
				finish();
			}
		});

	return (
		<SettingForm
			onSubmit={save}
			lost={current + next + again !== "" && m.master_password()}
			data-testid="password-form"
		>
			<Still isStill={changing.isRunning}>
				<MasterPasswordField
					id="password-current"
					label={m.password_current()}
					isFirst
					value={current}
					onChange={write(setCurrent)}
					error={problem.current}
				/>
				<MasterPasswordField
					id="password-next"
					label={m.password_new()}
					value={next}
					onChange={write(setNext)}
					hint={hint}
					error={problem.next}
				/>
				<MasterPasswordField
					id="password-again"
					label={m.password_again()}
					value={again}
					onChange={write(setAgain)}
					error={problem.again}
				/>
			</Still>
			<SettingText>{m.setting_kit_ends()}</SettingText>
			<SettingEnd>
				<Button
					onClick={close}
					disabled={changing.isRunning}
					className="phone:hidden"
				>
					{m.cancel()}
				</Button>
				<Button
					type="submit"
					variant="main"
					busy={changing.isRunning && m.password_busy()}
				>
					{m.password_change()}
				</Button>
			</SettingEnd>
		</SettingForm>
	);
}
