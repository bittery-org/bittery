import { errorText, isCancelled } from "@bittery/client-runtime/presentation";
import type { TeamPageData } from "@bittery/client-runtime/protocol";
import {
	useRuntimeClient,
	useRuntimeMutation,
} from "@bittery/client-runtime/react";
import { formatDate } from "@bittery/i18n/format/browser";
import { useI18n } from "@bittery/i18n/react";
import { Avatar, Button, Paper, PaperHeading, Row } from "@bittery/ui";
import { useQueryClient } from "@tanstack/react-query";
import { useToast } from "../frame/messages";
import { useItems } from "../items/items-provider";
import { firstNameOf } from "../vaults/people";
import { TEAM_KEYS } from "./use-team";

type LockedAccount = TeamPageData["lockedAccounts"][number];

/** Whoever was removed and can no longer sign in. Unlocking does not bring them back into the Team. */
export function LockedAccounts({
	teamId,
	accounts,
}: {
	teamId: string;
	accounts: readonly LockedAccount[];
}) {
	const { m } = useI18n();
	const toast = useToast();
	const runtime = useRuntimeClient();
	const queryClient = useQueryClient();
	const { accountId } = useItems();
	const unlocking = useRuntimeMutation({
		accountId: () => accountId,
		mutationFn: ({ userId }: LockedAccount, signal) =>
			runtime.unlockAccount(
				{ accountId: accountId ?? "", teamId, userId },
				{ signal },
			),
	});
	const unlock = async (account: LockedAccount) => {
		try {
			await unlocking.mutateAsync(account);
			toast(m.account_unlocked({ name: firstNameOf(account.name) }));
		} catch (error) {
			if (!isCancelled(error)) toast.error(errorText(error));
		} finally {
			for (const queryKey of TEAM_KEYS)
				void queryClient.invalidateQueries({ queryKey });
		}
	};
	if (accounts.length === 0) return null;
	return (
		<>
			<PaperHeading>{m.accounts_locked()}</PaperHeading>
			<Paper aria-label={m.accounts_locked()}>
				{accounts.map((account) => (
					<Row
						key={account.userId}
						id={account.userId}
						testId="locked-account-row"
						look="tall"
						hasWideActions
						picture={<Avatar name={account.name} />}
						title={account.name}
						titleText={account.name}
						marks={
							<span className="font-quiet text-ink-quiet text-small">
								{account.email}
							</span>
						}
						detail={m.account_locked_by({
							person: account.lockedBy,
							date: formatDate(new Date(account.lockedAt), {
								day: "numeric",
								month: "long",
								year: "numeric",
							}),
						})}
						actions={
							<Button
								variant="quiet"
								className="pointer-events-auto"
								disabled={unlocking.isPending}
								aria-label={m.account_unlock_for({ name: account.name })}
								onClick={() => void unlock(account)}
							>
								{m.account_unlock()}
							</Button>
						}
					/>
				))}
			</Paper>
		</>
	);
}
