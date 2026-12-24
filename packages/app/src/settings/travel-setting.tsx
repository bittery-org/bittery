import { errorText } from "@bittery/client-runtime/presentation";
import {
	useRuntimeClient,
	useRuntimeTravelMode,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, toast } from "@bittery/ui";
import { IconPlane } from "@bittery/ui/icons";
import { useState } from "react";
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

/** So many Vaults the Server can hide. */
const MOST_HIDDEN = 100;

/** Only this setting says that Travel mode is on. Nothing else in the app may tell that something is missing. */
export function TravelSetting() {
	const { m } = useI18n();
	const { accountId } = useItems();
	const travel = useRuntimeTravelMode(accountId);
	const isOn =
		travel.state === "ready" &&
		travel.value.lastVerifiedPolicy?.enabled === true;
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
	const runtime = useRuntimeClient();
	const { close } = useSettings();
	const { accountId, sortedVaults } = useItems();
	const [staying, setStaying] = useState<readonly string[]>(() =>
		sortedVaults.filter(({ type }) => type === "personal").map(({ id }) => id),
	);
	const hiddenVaultIds = sortedVaults
		.map(({ id }) => id)
		.filter((id) => !staying.includes(id));
	const isTooMuch = hiddenVaultIds.length > MOST_HIDDEN;
	const starting = useAttempt();
	const start = () =>
		starting.run(async () => {
			try {
				const { type } = await runtime.enableTravelMode({
					accountId: accountId ?? "",
					hiddenVaultIds,
				});
				if (type !== "confirmed") return void toast.error(m.travel_unknown());
				close();
				toast(m.travel_on_now());
			} catch (error) {
				toast.error(errorText(error));
			}
		});
	return (
		<SettingForm onSubmit={start} data-testid="travel-form">
			<SettingText>{m.travel_text()}</SettingText>
			<VaultsField
				label={m.travel_stays()}
				title={m.travel_choose()}
				vaultIds={staying}
				onChange={setStaying}
				hint={
					hiddenVaultIds.length === 0
						? m.travel_nothing_goes()
						: hiddenVaultIds.length === 1
							? m.travel_goes_one()
							: m.travel_goes({ count: hiddenVaultIds.length })
				}
				error={
					isTooMuch
						? m.travel_too_much({
								most: MOST_HIDDEN,
								count: hiddenVaultIds.length - MOST_HIDDEN,
							})
						: undefined
				}
			/>
			<SettingEnd>
				<Button
					type="submit"
					variant="main"
					data-first-focus
					disabled={hiddenVaultIds.length === 0 || isTooMuch}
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
	const runtime = useRuntimeClient();
	const { close } = useSettings();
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
				close();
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
