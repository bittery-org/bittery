import { isServerClosed } from "@bittery/api-contract";
import { apiQueryKeys } from "@bittery/shared/api-query";
import { useQuery } from "@tanstack/react-query";
import { useEffect, useEffectEvent } from "react";
import { useAccountServer } from "./account-server";

/**
 * Whether anybody may create an Account here. That is only so until the first person has one, and only
 * the Server knows it. So the answer also says that the Server is there at all.
 */
export function useSignUpIsOpen() {
	const { api, url } = useAccountServer();
	const { data, error, isError, isFetching, refetch } = useQuery({
		queryKey: [...apiQueryKeys.auth.registrationStatus, url],
		queryFn: async () =>
			(await api.auth.registrationStatus()).data.allowPublicSignup,
		// Whoever waits for the page would rather hear at once that nobody answers.
		retry: false,
		networkMode: "always",
		meta: { showsOwnError: true },
	});
	const isClosed = useLeaveClosedServer(error);
	return {
		isOpen: data,
		isSilent: isError && data === undefined && !isClosed,
		isAsking: isFetching,
		askAgain: () => void refetch(),
	};
}

/** Leads to the question for the whole address when that is why a request failed. */
export function useLeaveClosedServer(error: unknown): boolean {
	const { onClosed } = useAccountServer();
	const isClosed = isServerClosed(error);
	const leave = useEffectEvent(onClosed);
	useEffect(() => {
		if (isClosed) leave();
	}, [isClosed]);
	return isClosed;
}
