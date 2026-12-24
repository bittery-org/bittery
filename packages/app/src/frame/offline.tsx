import { useRuntimeSession } from "@bittery/client-runtime/react";
import { m } from "@bittery/i18n/paraglide/messages";
import { Problem, StatusLine } from "@bittery/ui";
import { IconOffline } from "@bittery/ui/icons";
import { useItems } from "../items/items-provider";
import { sayStateOf } from "./state-of";

/** Above every list while the Server does not answer: how old this is, and that nothing is lost. */
export function OfflineLine() {
	const { offline } = useRuntimeSession();
	if (!offline) return null;
	return (
		<StatusLine sign={<IconOffline />}>
			<b>{m.offline()}</b>{" "}
			{offline.completeAt
				? sayStateOf(offline.completeAt, m.offline_state, m.offline_state_day)
				: m.offline_incomplete()}{" "}
			{m.offline_changes()}
		</StatusLine>
	);
}

/** This Device never had anything. That must not look like an Account without Items. */
export function useHasNothingYet(): boolean {
	const { offline } = useRuntimeSession();
	const { items, trashedItems } = useItems();
	return (
		offline?.completeAt === null && items.length + trashedItems.length === 0
	);
}

export const NothingHereYet = () => (
	<Problem
		sign={<IconOffline />}
		title={m.offline_nothing_title()}
		testId="offline-nothing"
	>
		{m.offline_nothing_text()}
	</Problem>
);
