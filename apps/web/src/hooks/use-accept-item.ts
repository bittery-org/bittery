import { RuntimeRequestError } from "@bittery/client-runtime/client";
import { toRuntimeItemDraft } from "@bittery/client-runtime/presentation";
import {
	useRuntimeClient,
	useRuntimeMutation,
} from "@bittery/client-runtime/react";
import type { DecryptedItemData, ItemCategory } from "@bittery/shared/types";
import { useCallback } from "react";

export interface AcceptItemInput {
	accountId: string | null;
	vaultId: string;
	category: ItemCategory;
	data: DecryptedItemData;
}

/** Accept a typed Item draft; Runtime owns validation, encryption and durable dispatch. */
export function useAcceptItem() {
	const runtime = useRuntimeClient();
	const createItem = useRuntimeMutation({
		accountId: (input: Parameters<typeof runtime.createItem>[0]) =>
			input.accountId,
		mutationFn: (input: Parameters<typeof runtime.createItem>[0], signal) =>
			runtime.createItem(input, { signal }),
	});
	const accept = useCallback(
		async ({ accountId, vaultId, category, data }: AcceptItemInput) => {
			if (accountId === null) {
				throw new RuntimeRequestError(
					"AUTHENTICATION_REQUIRED",
					"No unlocked Account",
				);
			}
			return await createItem.mutateAsync({
				accountId,
				vaultId,
				draft: toRuntimeItemDraft(category, data),
			});
		},
		[createItem],
	);
	return { accept, isPending: createItem.isPending };
}
