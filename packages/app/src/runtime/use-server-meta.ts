import type { ApiClient } from "@bittery/api-contract";
import { apiQueries } from "@bittery/shared/api-query";
import { useQuery } from "@tanstack/react-query";
import { useMemo } from "react";

/**
 * What a Server says about itself, or nothing as long as that is not known. Each Account can have a Server
 * of its own, so the answer belongs to the address.
 */
export function useServerMeta(
	createApi: () => ApiClient,
	serverUrl: string,
	isNeeded = true,
) {
	// biome-ignore lint/correctness/useExhaustiveDependencies: a client lives as long as its Server
	const query = useMemo(() => apiQueries.meta(createApi()), [serverUrl]);
	const { data } = useQuery({
		...query,
		// Without the secret part, which says nothing about who answers.
		queryKey: [...query.queryKey, serverUrl.split("#")[0]],
		enabled: isNeeded,
		// Every page works without the answer.
		meta: { showsOwnError: true },
	});
	return data;
}

/** Whether this Server can send codes by email, or `undefined` while that is not known. */
export const useServerSendsMail = (
	createApi: () => ApiClient,
	serverUrl: string,
): boolean | undefined =>
	useServerMeta(createApi, serverUrl)?.capabilities.includes("mail");
