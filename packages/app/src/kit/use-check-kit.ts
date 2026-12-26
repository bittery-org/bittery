import {
	CURRENT_USER_RESOURCE,
	serverReadKey,
} from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useQueryClient } from "@tanstack/react-query";

/** Core compares, and tells the Server only that somebody has looked at the sheet. */
export function useCheckKit() {
	const runtime = useRuntimeClient();
	const queryClient = useQueryClient();
	return async (
		accountId: string,
		lastCharacters: string,
	): Promise<boolean> => {
		const isRight = await runtime.checkEmergencyKit({
			accountId,
			lastCharacters,
		});
		// The settings say when that was.
		if (isRight)
			void queryClient.invalidateQueries({
				queryKey: serverReadKey(CURRENT_USER_RESOURCE),
			});
		return isRight;
	};
}
