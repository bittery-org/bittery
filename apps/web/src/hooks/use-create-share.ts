import { isConnectionRequired } from "@bittery/client-runtime/presentation";
import type {
	ShareAccessMode,
	ShareExpiration,
} from "@bittery/client-runtime/protocol";
import {
	useRuntimeClient,
	useRuntimeMutation,
} from "@bittery/client-runtime/react";
import type { PublicDecryptedItemWithContext } from "@bittery/shared/types";
import type { CreatedShare, ShareProblem } from "@bittery/ui";
import { useI18n } from "@/providers/i18n-provider";

export interface CreateShareInput {
	item: PublicDecryptedItemWithContext;
	accessMode: ShareAccessMode;
	expiresIn: ShareExpiration;
	isOneTimeUse: boolean;
	allowedEmails?: string[];
}

const accountOf = (input: CreateShareInput) =>
	input.item.accountId ?? input.item.account?.accountId;

/** An online command that answers with the link, or with the reason why there is none. */
export function useCreateShare() {
	const runtime = useRuntimeClient();
	const { m } = useI18n();
	return useRuntimeMutation({
		accountId: accountOf,
		mutationFn: async (
			input: CreateShareInput,
			signal,
		): Promise<CreatedShare | ShareProblem> => {
			const answer = await runtime
				.createShare(
					{
						accountId: accountOf(input) ?? "",
						itemId: input.item.id,
						draft: {
							accessMode: input.accessMode,
							expiresIn: input.expiresIn,
							isOneTimeUse: input.isOneTimeUse,
							allowedEmails: input.allowedEmails,
							// This dialog does not ask for either of them.
							showSenderName: false,
							includeOneTimeSecret: false,
						},
					},
					{ signal },
				)
				.catch((error: unknown) => {
					// The Server may have made a link that nobody has now.
					if (isConnectionRequired(error))
						return { problem: m.sharing_item_dialog_problem_offline() };
					throw error;
				});
			if ("problem" in answer) return answer;
			if (answer.type === "shareLinkCreated")
				return {
					accountId: answer.accountId,
					itemId: answer.itemId,
					shareUrl: answer.link.shareUrl,
				};
			switch (answer.reason) {
				case "readOnly":
					return { problem: m.error_read_only() };
				case "itemMissing":
					return { problem: m.error_gone() };
				case "nothingToShare":
					return { problem: m.sharing_item_dialog_problem_only_code() };
			}
		},
	});
}
