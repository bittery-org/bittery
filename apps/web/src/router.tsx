import { isUnauthorizedApiError } from "@bittery/api-contract";
import { RuntimeRequestError } from "@bittery/client-runtime/client";
import {
	errorText,
	isConnectionRequired,
} from "@bittery/client-runtime/presentation";
import { RuntimeProvider } from "@bittery/client-runtime/react";
import { m } from "@bittery/i18n/paraglide/messages";
import { toast } from "@bittery/ui";
import {
	QueryCache,
	QueryClient,
	QueryClientProvider,
} from "@tanstack/react-query";
import { createRouter as createTanStackRouter } from "@tanstack/react-router";
import { PendingLoader } from "./components/loader";
import { runtimeClient } from "./lib/runtime";
import { I18nProvider } from "./providers/i18n-provider";
import { routeTree } from "./routeTree.gen";
import "./index.css";

export const queryClient = new QueryClient({
	queryCache: new QueryCache({
		onError: (error, query) => {
			// An unreachable Server behind a Runtime read already renders its own
			// offline-unavailable state, some pages show every error in place of their
			// content, and `SessionEndedNotice` asks for the password; a toast would only
			// repeat it.
			if (
				query.meta?.showsOwnError === true ||
				isUnauthorizedApiError(error) ||
				isConnectionRequired(error) ||
				(error instanceof RuntimeRequestError &&
					error.code === "AUTHENTICATION_REQUIRED")
			) {
				return;
			}
			toast.error(errorText(error), {
				action: {
					label: m.server_read_retry(),
					onClick: () => {
						queryClient.invalidateQueries();
					},
				},
			});
		},
	}),
	defaultOptions: {
		queries: {
			staleTime: 60 * 1000,
			// Core has already waited for the Server as long as it makes sense. Asking again on its
			// own would only keep the person waiting before they learn of it.
			retry: (failures, error) =>
				!(error instanceof RuntimeRequestError) && failures < 3,
		},
	},
});

export const getRouter = () => {
	const router = createTanStackRouter({
		routeTree,
		scrollRestoration: true,
		scrollToTopSelectors: ["#auth-scroll-area"],
		// A list and the card that opens in it are one place, so neither moves the other.
		getScrollRestorationKey: ({ state }) => state.scrollKey ?? state.key ?? "",
		defaultPreloadStaleTime: 0,
		defaultPendingMinMs: 350,
		context: { queryClient },
		defaultPendingComponent: PendingLoader,
		defaultNotFoundComponent: () => <div>Not Found</div>,
		Wrap: ({ children }) => (
			<I18nProvider>
				<QueryClientProvider client={queryClient}>
					<RuntimeProvider client={runtimeClient}>{children}</RuntimeProvider>
				</QueryClientProvider>
			</I18nProvider>
		),
	});
	return router;
};

declare module "@tanstack/react-router" {
	interface Register {
		router: ReturnType<typeof getRouter>;
	}
}
