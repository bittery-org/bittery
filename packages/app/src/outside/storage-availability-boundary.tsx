import { useRuntimeSession } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button } from "@bittery/ui";
import { IconRefresh, IconTriangleAlert } from "@bittery/ui/icons";
import type { ReactNode } from "react";
import { TellLanguage } from "../start/tell-language";
import { LostChangesNotice } from "./lost-changes-notice";
import { MessagePage } from "./message-page";
import { QuietLinks } from "./outside-page";
import { ResetLocalData } from "./reset-local-data";

function retryStorage(): void {
	// Explicit host restart retries opening storage; accepted work remains in the Replica.
	window.location.reload();
}

/** Around every page that works with an Account, before the app and in it. */
export function StorageAvailabilityBoundary({
	children,
	retry = retryStorage,
}: {
	children: ReactNode;
	retry?: () => void;
}) {
	const session = useRuntimeSession();
	const { m } = useI18n();
	if (
		session.state !== "unavailable" ||
		session.code !== "STORAGE_UNAVAILABLE"
	) {
		return (
			<>
				<TellLanguage />
				{children}
				<LostChangesNotice />
			</>
		);
	}
	return (
		<MessagePage
			sign={<IconTriangleAlert />}
			title={m.runtime_storage_unavailable_title()}
			text={m.runtime_storage_unavailable_description()}
		>
			<Button variant="main" size="wide" onClick={retry}>
				<IconRefresh />
				{m.runtime_storage_unavailable_retry()}
			</Button>
			<QuietLinks>
				<ResetLocalData onReset={retry} />
			</QuietLinks>
		</MessagePage>
	);
}
