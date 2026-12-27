import { isUnauthorizedApiError } from "@bittery/api-contract";
import { RuntimeRequestError } from "@bittery/client-runtime/client";
import {
	errorText,
	isConnectionRequired,
} from "@bittery/client-runtime/presentation";
import { m } from "@bittery/i18n/paraglide/messages";
import { toast } from "@bittery/ui";
import { QueryCache, QueryClient } from "@tanstack/react-query";

export function createQueryClient(): QueryClient {
	const queryClient = new QueryClient({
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
						label: m.try_again(),
						onClick: () => {
							queryClient.invalidateQueries();
						},
					},
				});
			},
		}),
		defaultOptions: {
			// Core and the Server on this computer still work when the OS reports no network.
			mutations: { networkMode: "always" },
			queries: {
				networkMode: "always",
				staleTime: 60 * 1000,
				// Core has already waited for the Server as long as it makes sense. Asking again on its
				// own would only keep the person waiting before they learn of it.
				retry: (failures, error) =>
					!(error instanceof RuntimeRequestError) && failures < 3,
			},
		},
	});
	return queryClient;
}
