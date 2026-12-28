import { knockAt, OpenApp, type Platform, requireUnlocked } from "@bittery/app";
import { useRuntimeAccountIdentity } from "@bittery/client-runtime/react";
import { createApiClientForServer } from "@bittery/shared/api-client-factory";
import { RELEASES_PAGE_URL } from "@bittery/shared/releases";
import { createFileRoute, Outlet, useNavigate } from "@tanstack/react-router";
import { convertFileSrc } from "@tauri-apps/api/core";
import { useMemo } from "react";
import { askServer } from "@/lib/ask-server";
import { restart, saveFile } from "@/lib/native";

export const Route = createFileRoute("/_app")({
	// The open Item, on every page: a search shows Items everywhere.
	validateSearch: ({ itemId }: { itemId?: unknown }): { itemId?: string } => ({
		itemId: typeof itemId === "string" ? itemId : undefined,
	}),
	beforeLoad: ({ context, location }) =>
		requireUnlocked(context.runtimeClient, location),
	component: AppLayout,
});

/** The Account is here, so the person has agreed to its Server. */
const allowed = { insecureTransportConfirmed: true };

function AppLayout() {
	const navigate = useNavigate();
	const identity = useRuntimeAccountIdentity();
	const serverUrl = identity?.serverUrl ?? "";
	const platform = useMemo(
		(): Omit<Platform, "onLogOut"> => ({
			serverUrl,
			usesDesktopServer: identity?.usesDesktopServer === true,
			version: import.meta.env.VITE_APP_VERSION,
			releasesUrl: RELEASES_PAGE_URL,
			publicApi: () =>
				createApiClientForServer(serverUrl, undefined, {
					// The Account is here, so the person has agreed to its Server.
					insecureTransportConfirmed: true,
					clientPlatform: "desktop",
					fetch: askServer(serverUrl, allowed),
				}),
			pictureKey: identity?.pictureKey ?? undefined,
			serverPicture: (address) => convertFileSrc(address, "bittery-picture"),
			knock: () =>
				knockAt(
					serverUrl,
					askServer(serverUrl, { ...allowed, asStranger: true }),
				),
			onRepairAddress: () =>
				void navigate({
					to: "/settings",
					search: { setting: "privateAccess" },
				}),
			onNewAddress: () =>
				void navigate({ to: "/login", search: { isAdding: true } }),
			openFile: async (bytes, name) =>
				void (await saveFile(new Blob([bytes]), name, { isOwn: false })),
			onAddAccount: () =>
				void navigate({
					to: "/login",
					search: { isAdding: true },
					ignoreBlocker: true,
				}),
		}),
		[serverUrl, identity?.pictureKey, identity?.usesDesktopServer, navigate],
	);
	return (
		<OpenApp platform={platform} onRetryStorage={() => void restart()}>
			<Outlet />
		</OpenApp>
	);
}
