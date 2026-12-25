import { useRuntimeSession } from "@bittery/client-runtime/react";
import { useQueryClient } from "@tanstack/react-query";
import { useNavigate, useRouter } from "@tanstack/react-router";
import { type ReactNode, useEffect, useState } from "react";
import { whyGivenUp } from "../account/given-up";
import { LogOutQuestion } from "../account/log-out-question";
import { NewAddressNotice } from "../door/new-address-notice";
import { AppFrame } from "../frame/app-frame";
import { OldAppLine } from "../frame/old-app-notice";
import { UnsavedChangesNotice } from "../items/unsaved-changes-notice";
import { SessionEndedNotice } from "../outside/session-ended-notice";
import { StorageAvailabilityBoundary } from "../outside/storage-availability-boundary";
import { type Platform, PlatformProvider } from "../platform";
import { useForgottenNotes } from "./account-notes";
import { usePagesAhead } from "./pages-ahead";

/** Everything around the pages of an unlocked Account, for Web and Desktop. */
export function OpenApp({
	platform,
	onRetryStorage,
	children,
}: {
	platform: Omit<Platform, "onLogOut">;
	/** Where a new page is not enough to open the local data again. */
	onRetryStorage?: () => void;
	children: ReactNode;
}) {
	const session = useRuntimeSession();
	const isGivenUp = whyGivenUp(session) !== null;
	useForgottenNotes();
	usePagesAhead();
	// It can be locked while a page is open: by the clock, in the menu or in another tab. Somebody who
	// logs out stays, because the question may still have to say what is left.
	return (
		<StorageAvailabilityBoundary retry={onRetryStorage}>
			{isGivenUp ? (
				<LeaveGivenUpApp />
			) : session.state === "locked" ? (
				<LeaveLockedApp />
			) : (
				<Pages platform={platform}>{children}</Pages>
			)}
		</StorageAvailabilityBoundary>
	);
}

/** What was open here may not be there any more after a new sign-in, so nothing leads back to it. */
function LeaveGivenUpApp() {
	const queryClient = useQueryClient();
	const navigate = useNavigate();
	useEffect(() => {
		queryClient.clear();
		void navigate({ to: "/login", replace: true, ignoreBlocker: true });
	}, [queryClient, navigate]);
	return null;
}

function LeaveLockedApp() {
	const queryClient = useQueryClient();
	const router = useRouter();
	// Runs the guard of the route again, and that one knows where to go.
	useEffect(() => {
		queryClient.clear();
		void router.invalidate();
	}, [queryClient, router]);
	return null;
}

function Pages({
	platform,
	children,
}: {
	platform: Omit<Platform, "onLogOut">;
	children: ReactNode;
}) {
	const [isLoggingOut, setIsLoggingOut] = useState(false);
	const navigate = useNavigate();
	return (
		<PlatformProvider
			platform={{ ...platform, onLogOut: () => setIsLoggingOut(true) }}
		>
			<AppFrame
				notices={
					<>
						<SessionEndedNotice />
						<NewAddressNotice />
						<UnsavedChangesNotice />
						<OldAppLine />
					</>
				}
			>
				{children}
			</AppFrame>
			<LogOutQuestion
				open={isLoggingOut}
				onOpenChange={setIsLoggingOut}
				onDone={() => void navigate({ to: "/login" })}
			/>
		</PlatformProvider>
	);
}
