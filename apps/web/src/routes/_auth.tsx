import {
	AccountServerProvider,
	StorageAvailabilityBoundary,
	WaitingPage,
} from "@bittery/app";
import { createFileRoute, Outlet } from "@tanstack/react-router";
import { useEffect } from "react";
import { getServerUrl } from "@/lib/auth-server";
import { startRuntime } from "@/lib/runtime";

/** The one page that takes the whole address. A new page, because this one works with an Account. */
function Leave() {
	useEffect(() => location.replace("/open"), []);
	return <WaitingPage />;
}

/** The pages before the app. */
export const Route = createFileRoute("/_auth")({
	beforeLoad: startRuntime,
	component: () => (
		<AccountServerProvider
			url={getServerUrl()}
			platform="web"
			closedPage={<Leave />}
		>
			<StorageAvailabilityBoundary>
				<Outlet />
			</StorageAvailabilityBoundary>
		</AccountServerProvider>
	),
});
