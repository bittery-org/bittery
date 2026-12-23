import { useRuntimeSession } from "@bittery/client-runtime/react";
import { cn, SidebarInset, SidebarProvider, SidebarTrigger } from "@bittery/ui";
import { useQueryClient } from "@tanstack/react-query";
import {
	createFileRoute,
	Outlet,
	redirect,
	useMatch,
	useRouter,
	useRouterState,
} from "@tanstack/react-router";
import { useEffect } from "react";
import { AppSidebar } from "@/components/layout/sidebar";
import { RevealLoader } from "@/components/loader";
import { SessionEndedNotice } from "@/components/session-ended-notice";
import { UnsavedChangesNotice } from "@/components/unsaved-changes-notice";
import { runtimeClient } from "@/lib/crypto";
import {
	evaluateRuntimeSessionAccess,
	settledRuntimeSession,
} from "@/lib/runtime-session";
import { RecipientKeyVerificationProvider } from "@/providers/recipient-key-verification-provider";

export const Route = createFileRoute("/_app")({
	component: AppLayout,
	// The Runtime's own published session is the gate. The guard it replaces read a
	// credential store that Sign-in had primed with the literal `"runtime-session"`, which
	// `api-client-factory` then sent as a bearer token.
	beforeLoad: async ({ location }) => {
		// A prerender has no Worker and renders nothing account-scoped.
		if (typeof window === "undefined") return;
		const to = evaluateRuntimeSessionAccess(
			await settledRuntimeSession(runtimeClient.session()),
		);
		// Unlocking leads back to the requested page. `/home` is where it leads anyway.
		if (to !== null)
			throw redirect({
				to,
				search:
					location.pathname === "/home"
						? undefined
						: { redirect: location.href },
			});
	},
});

/** The app can be locked while a page is open: by the clock, in the menu or in another tab. */
function AppLayout() {
	const { state } = useRuntimeSession();
	return state === "locked" ? <LeaveLockedApp /> : <OpenApp />;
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
	const isVaultsRoute = !!useMatch({
		from: "/_app/vaults",
		shouldThrow: false,
	});

	return (
		<RecipientKeyVerificationProvider>
			<SidebarProvider className="h-svh overflow-hidden">
				<AppSidebar />
				<SidebarInset className="min-h-0 overflow-hidden">
					<header className="absolute top-0 z-[50] flex h-11 shrink-0 items-center gap-2 xl:h-12">
						<div className="flex items-center gap-2 px-4">
							<SidebarTrigger className="-ml-1" />
						</div>
					</header>
					<SessionEndedNotice />
					<UnsavedChangesNotice />
					<div
						id="app-scroll-area"
						className={cn(
							"flex min-h-0 flex-1 flex-col",
							isVaultsRoute
								? "overflow-hidden"
								: "gap-4 overflow-y-auto px-5 pt-11 pb-4 lg:pl-13 xl:pt-12",
						)}
					>
						<Outlet />
					</div>
				</SidebarInset>
				<RevealLoader isLoading={isLoading} />
			</SidebarProvider>
		</RecipientKeyVerificationProvider>
	);
}
