import {
	AccountServerProvider,
	StorageAvailabilityBoundary,
} from "@bittery/app";
import { createFileRoute, Outlet } from "@tanstack/react-router";
import { getServerUrl } from "@/lib/auth-server";
import { startRuntime } from "@/lib/runtime";

/** The pages before the app. */
export const Route = createFileRoute("/_auth")({
	beforeLoad: startRuntime,
	component: () => (
		<AccountServerProvider url={getServerUrl()} platform="web">
			<StorageAvailabilityBoundary>
				<Outlet />
			</StorageAvailabilityBoundary>
		</AccountServerProvider>
	),
});
