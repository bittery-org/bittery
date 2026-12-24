import { useI18n } from "@bittery/i18n/react";
import { Button, Problem } from "@bittery/ui";
import { IconCircleAlert, IconOffline, IconRefresh } from "@bittery/ui/icons";

/** For a page that only the Server can fill. It never shows an answer that nobody has given. */
export function ServerProblem({
	isOffline,
	onRetry,
}: {
	isOffline: boolean;
	onRetry: () => void;
}) {
	const { m } = useI18n();
	return (
		<Problem
			sign={isOffline ? <IconOffline /> : <IconCircleAlert />}
			title={isOffline ? m.server_needed() : m.server_strange()}
			testId={isOffline ? "server-read-offline" : "server-read-failed"}
			actions={
				<Button size="big" onClick={onRetry}>
					<IconRefresh />
					{m.try_again()}
				</Button>
			}
		>
			{isOffline ? m.server_needed_text() : m.server_strange_text()}
		</Problem>
	);
}
