import {
	OpenApp,
	type Platform,
	requireUnlocked,
	saveFile,
} from "@bittery/app";
import { useRuntimeAccountIdentity } from "@bittery/client-runtime/react";
import { createApiClientForServer } from "@bittery/shared/api-client-factory";
import { createFileRoute, Outlet, useNavigate } from "@tanstack/react-router";
import { useMemo } from "react";
import { askServer } from "@/lib/ask-server";
import { restart } from "@/lib/native";

export const Route = createFileRoute("/_app")({
	// The open Item, on every page: a search shows Items everywhere.
	validateSearch: ({ itemId }: { itemId?: unknown }): { itemId?: string } => ({
		itemId: typeof itemId === "string" ? itemId : undefined,
	}),
	beforeLoad: ({ context, location }) =>
		requireUnlocked(context.runtimeClient, location),
	component: AppLayout,
});

function AppLayout() {
	const navigate = useNavigate();
	const serverUrl = useRuntimeAccountIdentity()?.serverUrl ?? "";
	const platform = useMemo(
		(): Omit<Platform, "onLogOut"> => ({
			serverUrl,
			version: import.meta.env.VITE_APP_VERSION,
			publicApi: () =>
				createApiClientForServer(serverUrl, undefined, {
					// The Account is here, so the person has agreed to its Server.
					insecureTransportConfirmed: true,
					clientPlatform: "desktop",
					fetch: askServer(true),
				}),
			invitationUrl: (token) => `${serverUrl}/invite#${token}`,
			openFile: async (bytes, name) => void (await saveFile(bytes, name)),
			onAddAccount: () =>
				void navigate({ to: "/login", search: { isAdding: true } }),
		}),
		[serverUrl, navigate],
	);
	return (
		<OpenApp platform={platform} onRetryStorage={() => void restart()}>
			<Outlet />
		</OpenApp>
	);
}
