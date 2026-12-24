import { AppFrame, UnsavedChangesNotice } from "@bittery/app";
import { useRuntimeSession } from "@bittery/client-runtime/react";
import { useQueryClient } from "@tanstack/react-query";
import {
	createFileRoute,
	Outlet,
	redirect,
	useRouter,
	useRouterState,
} from "@tanstack/react-router";
import { useEffect } from "react";
import { z } from "zod";
import { RevealLoader } from "@/components/loader";
import { SessionEndedNotice } from "@/components/session-ended-notice";
import { StorageAvailabilityBoundary } from "@/components/storage-availability-boundary";
import { isUnlocked } from "@/lib/runtime-session";
import { WebPlatform } from "@/providers/web-platform";

export const Route = createFileRoute("/_app")({
	// The open Item, on every page: a search shows Items everywhere.
	validateSearch: z.object({ itemId: z.string().optional() }),
	component: AppLayout,
	beforeLoad: async ({ location }) => {
		// A prerender has no Worker and renders nothing account-scoped.
		if (typeof window === "undefined" || (await isUnlocked())) return;
		throw redirect({
			to: "/login",
			// Unlocking leads back to the requested page. `/vaults` is where it leads anyway.
			search:
				location.href === "/vaults" ? undefined : { redirect: location.href },
		});
	},
});

/** The app can be locked while a page is open: by the clock, in the menu or in another tab. */
function AppLayout() {
	const { state } = useRuntimeSession();
	return (
		<StorageAvailabilityBoundary>
			{state === "locked" ? <LeaveLockedApp /> : <OpenApp />}
		</StorageAvailabilityBoundary>
	);
}

function LeaveLockedApp() {
	const queryClient = useQueryClient();
	const router = useRouter();
	// Runs the guard above again, and that one knows where to go.
	useEffect(() => {
		queryClient.clear();
		void router.invalidate();
	}, [queryClient, router]);
	return null;
}

function OpenApp() {
	const isLoading = useRouterState({ select: (s) => s.isLoading });
	return (
		<WebPlatform>
			<AppFrame
				notices={
					<>
						<SessionEndedNotice />
						<UnsavedChangesNotice />
					</>
				}
			>
				<Outlet />
			</AppFrame>
			<RevealLoader isLoading={isLoading} />
		</WebPlatform>
	);
}
