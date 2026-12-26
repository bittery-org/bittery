import { errorText } from "@bittery/client-runtime/presentation";
import {
	useRuntimeClient,
	useRuntimeTravelMode,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, Still } from "@bittery/ui";
import { IconPlane } from "@bittery/ui/icons";
import { useState } from "react";
import { useToast } from "../frame/messages";
import { useItems } from "../items/items-provider";
import { useAttempt } from "../outside/use-attempt";
import { MasterPasswordField } from "./master-password-field";
import {
	SettingEnd,
	SettingForm,
	SettingRow,
	SettingText,
} from "./setting-row";
import { useSettings } from "./settings-context";
import { isWrongPassword } from "./use-credentials";
import { VaultsField } from "./vaults-field";

/** Only this setting says that Travel mode is on. Nothing else in the app may tell that something is missing. */
export function TravelSetting() {
	const { m } = useI18n();
	const { accountId } = useItems();
	const travel = useRuntimeTravelMode(accountId);
	const isOn = travel.state === "ready" && travel.value.isOn;
	return (
		<SettingRow
			id="travel"
			sign={<IconPlane />}
			name={m.travel()}
			state={isOn ? m.travel_is_on() : m.travel_what()}
		>
			{isOn ? <EndTravel /> : <BeginTravel />}
		</SettingRow>
	);
}

function BeginTravel() {
	const { m } = useI18n();
	const toast = useToast();
	const runtime = useRuntimeClient();
	const { finish } = useSettings();
	const { accountId, sortedVaults } = useItems();
	const [first] = useState<readonly string[]>(() =>
		sortedVaults.filter(({ type }) => type === "personal").map(({ id }) => id),
	);
	const [staying, setStaying] = useState(first);
	const going = sortedVaults.filter(({ id }) => !staying.includes(id)).length;
	const starting = useAttempt();
	const start = () =>
		starting.run(async () => {
			try {
				const { type } = await runtime.enableTravelMode({
					accountId: accountId ?? "",
					stayingVaultIds: [...staying],
				});
				if (type !== "confirmed") return void toast.error(m.travel_unknown());
				finish();
				toast(m.travel_on_now());
			} catch (error) {
				toast.error(errorText(error));
			}
		});
	return (
		<SettingForm
			onSubmit={start}
			lost={staying !== first && m.travel()}
			data-testid="travel-form"
		>
			<SettingText>{m.travel_text()}</SettingText>
			<Still isStill={starting.isRunning}>
				<VaultsField
					label={m.travel_stays()}
					title={m.travel_choose()}
					vaultIds={staying}
					onChange={setStaying}
					hint={
						going === 0
							? m.travel_nothing_goes()
							: going === 1
								? m.travel_goes_one()
								: m.travel_goes({ count: going })
					}
				/>
			</Still>
			<SettingEnd>
				<Button
					type="submit"
					variant="main"
					data-first-focus
					disabled={going === 0}
					busy={starting.isRunning && m.travel_begin_busy()}
				>
					{m.travel_begin()}
				</Button>
			</SettingEnd>
		</SettingForm>
	);
}

function EndTravel() {
	const { m } = useI18n();
	const toast = useToast();
	const runtime = useRuntimeClient();
	const { finish } = useSettings();
	const { accountId } = useItems();
	const [masterPassword, setMasterPassword] = useState("");
	const [error, setError] = useState<string>();
	const ending = useAttempt();
	const end = () =>
		ending.run(async () => {
			const fail = (text: string) => {
				setError(text);
				document.getElementById("travel-password")?.focus();
			};
			if (masterPassword === "") return fail(m.master_password_missing());
			try {
				const { type } = await runtime.disableTravelMode({
					accountId: accountId ?? "",
					masterPassword,
				});
				// The Server says no in the same way to a wrong password and to an old sign-in.
				if (type === "retryRequired") return fail(m.travel_still_on());
				if (type !== "confirmed") return fail(m.travel_unknown());
				finish();
				toast(m.travel_off_now());
			} catch (cause) {
				fail(
					isWrongPassword(cause)
						? m.error_master_password_wrong()
						: errorText(cause, m.error_master_password_wrong()),
				);
			}
		});
	return (
		<SettingForm onSubmit={end} data-testid="travel-end-form">
			<SettingText>{m.travel_on_text()}</SettingText>
			<MasterPasswordField
				id="travel-password"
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
					type="submit"
					variant="main"
					busy={ending.isRunning && m.travel_end_busy()}
				>
					{m.travel_end()}
				</Button>
			</SettingEnd>
		</SettingForm>
	);
}
