import { useI18n } from "@bittery/i18n/react";
import { Button } from "@bittery/ui";
import { IconOffline, IconRefresh } from "@bittery/ui/icons";
import type { ReactNode } from "react";
import { MessagePage } from "./message-page";
import { QuietLinks } from "./outside-page";

/** No connection, or a Server that does not answer. From here nobody can tell which. */
export function SilentServerPage({
	onRetry,
	isRetrying,
	children,
}: {
	onRetry: () => void;
	isRetrying: boolean;
	/** Another way to go on. */
	children?: ReactNode;
}) {
	const { m } = useI18n();
	return (
		<MessagePage
			sign={<IconOffline />}
			title={m.outside_silent_title()}
			text={m.outside_silent_text()}
		>
			<Button
				variant="main"
				size="wide"
				onClick={onRetry}
				busy={isRetrying && m.outside_waiting()}
			>
				<IconRefresh />
				{m.outside_silent_retry()}
			</Button>
			{children && <QuietLinks>{children}</QuietLinks>}
		</MessagePage>
	);
}
