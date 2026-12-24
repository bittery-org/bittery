import { useRuntimeTravelMode } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button } from "@bittery/ui";
import { useItems } from "../items/items-provider";
import { SettingEnd, SettingText, settingStack } from "./setting-row";
import { useSettings } from "./settings-context";

export function useIsTravelling(): boolean {
	const { accountId } = useItems();
	const travel = useRuntimeTravelMode(accountId);
	return travel.state === "ready" && travel.value.isOn;
}

/**
 * New credentials lock every Vault again, and during a journey not all of them are here. Only the open
 * card says so, because whoever looks over the shoulder should not learn it from the list.
 */
export function JourneyFirst() {
	const { m } = useI18n();
	const { open } = useSettings();
	return (
		<div className={settingStack} data-testid="journey-first">
			<SettingText>{m.travel_first()}</SettingText>
			<SettingEnd>
				<Button data-first-focus onClick={() => open("travel")}>
					{m.travel_to_setting()}
				</Button>
			</SettingEnd>
		</div>
	);
}
