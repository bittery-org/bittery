import { ServerProblem } from "@bittery/app";
import { isConnectionRequired } from "@bittery/client-runtime/presentation";
import { type ErrorComponentProps, useRouter } from "@tanstack/react-router";

/**
 * The error surface of a route whose guard needs an online-only Server read, such as the role of the
 * User. Retry runs the guard again.
 */
export function ServerReadRouteError({ error }: ErrorComponentProps) {
	const router = useRouter();
	return (
		<ServerProblem
			isOffline={isConnectionRequired(error)}
			onRetry={() => void router.invalidate()}
		/>
	);
}
