import type { ApiClient } from "@bittery/api-contract";
import { apiQueries } from "@bittery/shared/api-query";
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";

/** Whether this Server can send codes by email, or `undefined` while that is not known. */
export function useServerSendsMail(
	createApi: () => ApiClient,
): boolean | undefined {
	const [api] = useState(createApi);
	const { data } = useQuery({
		...apiQueries.meta(api),
		// The page works without the answer, and whatever needs mail shows its own error.
		meta: { showsOwnError: true },
	});
	return data?.capabilities.includes("mail");
}
