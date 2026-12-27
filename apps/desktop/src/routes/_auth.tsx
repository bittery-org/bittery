import {
	AccountServerProvider,
	isLocalServer,
	returnPathSearch,
	StorageAvailabilityBoundary,
} from "@bittery/app";
import { deriveActiveAccountDisplayIdentity } from "@bittery/client-runtime/presentation";
import {
	useRuntimeClient,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import {
	createFileRoute,
	Outlet,
	retainSearchParams,
	useNavigate,
} from "@tanstack/react-router";
import { askServer } from "@/lib/ask-server";
import {
	abandonLocalSetup,
	restart,
	restoreBackup,
	startLocalServer,
} from "@/lib/native";
import { useOfferedAddress } from "@/lib/offered-address";

interface OutsideSearch {
	/** The page to open afterwards. */
	redirect?: string;
	/** Somebody signs in to one more Account. The others stay as they are. */
	isAdding?: true | undefined;
}

/** An Account already knows its Server and a link names one. */
export const Route = createFileRoute("/_auth")({
	validateSearch: (search: Record<string, unknown>): OutsideSearch => ({
		...returnPathSearch(search),
		...(search.isAdding === true && { isAdding: true }),
	}),
	search: { middlewares: [retainSearchParams(["isAdding"])] },
	component: OutsideLayout,
});

function OutsideLayout() {
	const { isAdding = false } = Route.useSearch();
	const runtime = useRuntimeClient();
	const session = useRuntimeSession();
	const navigate = useNavigate();
	const offered = useOfferedAddress();
	const serverUrl = deriveActiveAccountDisplayIdentity(session)?.serverUrl;
	const suggestion = serverUrl && isLocalServer(serverUrl) ? "" : serverUrl;
	const canChooseLocal =
		!offered &&
		(isAdding ||
			(!serverUrl &&
				(session.state === "signedOut" || session.state === "missing"))) &&
		!session.accounts.some(
			({ displayIdentity }) =>
				displayIdentity && isLocalServer(displayIdentity.serverUrl),
		);
	/** Whoever cannot go on here goes on with an Account that somebody can still open. */
	const other = session.accounts.find(
		({ accountId, access }) =>
			accountId !== session.accountId && access !== "signedOut",
	);
	return (
		<StorageAvailabilityBoundary retry={() => void restart()}>
			<AccountServerProvider
				key={isAdding ? `adding ${offered}` : "own"}
				url={isAdding ? null : (serverUrl ?? null)}
				isAllowed
				platform="desktop"
				startLocalServer={canChooseLocal ? startLocalServer : undefined}
				restoreBackup={
					canChooseLocal
						? (key, moving) => restoreBackup({ key, moving })
						: undefined
				}
				abandonLocalSetup={abandonLocalSetup}
				fetch={(address, insecureTransportConfirmed) =>
					askServer(address, { insecureTransportConfirmed })
				}
				onAskAgain={() =>
					void navigate({ to: "/login", search: { isAdding: true } })
				}
				suggestion={offered ?? suggestion ?? import.meta.env.VITE_SERVER_URL}
				onBack={
					isAdding
						? () =>
								void navigate({
									to: "/login",
									// Without its name it would be kept.
									search: { isAdding: undefined },
								})
						: other && (() => runtime.selectAccount(other.accountId))
				}
			>
				<Outlet />
			</AccountServerProvider>
		</StorageAvailabilityBoundary>
	);
}
