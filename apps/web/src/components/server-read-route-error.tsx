import { isConnectionRequired } from "@bittery/client-runtime/presentation";
import { Button } from "@bittery/ui";
import { IconCircleAlert as CircleWarning } from "@bittery/ui/icons";
import { type ErrorComponentProps, useRouter } from "@tanstack/react-router";
import { useI18n } from "@/providers/i18n-provider";

/**
 * An online-only Server read that is not available: offline (the Server could not be reached)
 * or failed. Neither lets the page render on an assumed answer.
 */
export function ServerReadUnavailable({
	offline,
	onRetry,
}: {
	offline: boolean;
	onRetry: () => void;
}) {
	const { m } = useI18n();
	return (
		<div className="mx-auto w-full max-w-6xl">
			<div
				className="rounded-lg border bg-card p-4 text-center"
				data-testid={offline ? "server-read-offline" : "server-read-failed"}
			>
				<CircleWarning className="mx-auto h-8 w-8 text-muted-foreground" />
				<p className="mt-3 font-medium">
					{offline
						? m.server_read_offline_title()
						: m.server_read_failed_title()}
				</p>
				<p className="mt-1 text-muted-foreground text-sm">
					{offline
						? m.server_read_offline_description()
						: m.server_read_failed_description()}
				</p>
				<Button variant="outline" size="sm" className="mt-4" onClick={onRetry}>
					{m.server_read_retry()}
				</Button>
			</div>
		</div>
	);
}

/**
 * The error surface of a route whose guard needs an online-only Server read (the current
 * User's role, or entitlements). Guards reject with the Runtime's error: an unreachable
 * Server (`CONNECTION_REQUIRED`) is an explicit offline-unavailable state, distinct from a
 * failed answer. Retry re-runs the guard.
 */
export function ServerReadRouteError({ error }: ErrorComponentProps) {
	const router = useRouter();
	return (
		<ServerReadUnavailable
			offline={isConnectionRequired(error)}
			onRetry={() => void router.invalidate()}
		/>
	);
}
