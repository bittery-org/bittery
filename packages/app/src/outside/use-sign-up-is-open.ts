import { apiQueryKeys } from "@bittery/shared/api-query";
import { useQuery } from "@tanstack/react-query";
import { useAccountServer } from "./account-server";

/**
 * Whether anybody may create an Account here. That is only so until the first person has one, and only
 * the Server knows it. So the answer also says that the Server is there at all.
 */
export function useSignUpIsOpen() {
	const { api, url } = useAccountServer();
	const { data, isError, isFetching, refetch } = useQuery({
		queryKey: [...apiQueryKeys.auth.registrationStatus, url],
		queryFn: async () =>
			(await api.auth.registrationStatus()).data.allowPublicSignup,
		// Whoever waits for the page would rather hear at once that nobody answers.
		retry: false,
		networkMode: "always",
		meta: { showsOwnError: true },
	});
	return {
		isOpen: data,
		isSilent: isError && data === undefined,
		isAsking: isFetching,
		askAgain: () => void refetch(),
	};
}
