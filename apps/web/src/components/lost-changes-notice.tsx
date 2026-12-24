import {
	useRuntimeClient,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import { Question } from "@bittery/ui";
import { useI18n } from "@/providers/i18n-provider";

/** Core keeps the count until someone has confirmed it here. */
export function LostChangesNotice() {
	const { m } = useI18n();
	const client = useRuntimeClient();
	const affected = useRuntimeSession().accounts.filter(
		(account) => (account.lostChanges ?? 0) > 0,
	);
	return (
		<Question
			open={affected.length > 0}
			testId="lost-changes-dialog"
			title={m.local_data_lost_title()}
			description={m.local_data_lost_description()}
			confirmLabel={m.local_data_lost_acknowledge()}
			staysOpen
			onConfirm={() => {
				// An unconfirmed notice simply stays open.
				for (const { accountId } of affected)
					void client.acknowledgeLostChanges(accountId).catch(() => {});
			}}
		>
			<ul className="divide-y rounded-in bg-well text-small shadow-well">
				{affected.map((account) => (
					<li
						key={account.accountId}
						className="flex justify-between gap-3 px-3 py-2"
					>
						<span className="break-all font-medium">
							{account.displayIdentity?.email ?? account.accountId}
						</span>
						<span className="shrink-0 text-ink-soft">
							{account.lostChanges === 1
								? m.local_data_lost_count()
								: m.local_data_lost_count_plural({
										count: account.lostChanges ?? 0,
									})}
						</span>
					</li>
				))}
			</ul>
		</Question>
	);
}
