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
import type { CreatedShare } from "@bittery/ui";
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

/** An online command. Its error is text for the person who asked for the link. */
export function useCreateShare() {
	const runtime = useRuntimeClient();
	const { m } = useI18n();
	return useRuntimeMutation({
		accountId: accountOf,
		mutationFn: async (
			input: CreateShareInput,
			signal,
		): Promise<CreatedShare> => {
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
						},
					},
					{ signal },
				)
				.catch((error: unknown) => {
					throw new Error(
						isConnectionRequired(error)
							? m.sharing_item_dialog_problem_offline()
							: m.sharing_item_dialog_toast_create_error(),
						{ cause: error },
					);
				});
			if (answer.type === "shareLinkCreated")
				return {
					accountId: answer.accountId,
					itemId: answer.itemId,
					shareUrl: answer.link.shareUrl,
				};
			switch (answer.reason) {
				case "limitReached":
					throw new Error(m.sharing_item_dialog_problem_limit_reached());
				case "notInPlan":
					throw new Error(m.sharing_item_dialog_problem_not_in_plan());
				default:
					throw new Error(m.sharing_item_dialog_toast_create_error());
			}
		},
	});
}
