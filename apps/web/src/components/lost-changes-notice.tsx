import {
	useRuntimeClient,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import {
	AlertDialog,
	AlertDialogAction,
	AlertDialogContent,
	AlertDialogDescription,
	AlertDialogFooter,
	AlertDialogHeader,
	AlertDialogTitle,
} from "@bittery/ui";
import { useI18n } from "@/providers/i18n-provider";

/** Core keeps the count until someone has confirmed it here. */
export function LostChangesNotice() {
	const { m } = useI18n();
	const client = useRuntimeClient();
	const affected = useRuntimeSession().accounts.filter(
		(account) => (account.lostChanges ?? 0) > 0,
	);
	return (
		<AlertDialog open={affected.length > 0}>
			<AlertDialogContent data-testid="lost-changes-dialog">
				<AlertDialogHeader>
					<AlertDialogTitle>{m.local_data_lost_title()}</AlertDialogTitle>
					<AlertDialogDescription>
						{m.local_data_lost_description()}
					</AlertDialogDescription>
				</AlertDialogHeader>
				<ul className="divide-y rounded-lg border bg-card text-sm">
					{affected.map((account) => (
						<li
							key={account.accountId}
							className="flex justify-between gap-3 px-3 py-2"
						>
							<span className="break-all font-medium">
								{account.displayIdentity?.email ?? account.accountId}
							</span>
							<span className="shrink-0 text-muted-foreground">
								{account.lostChanges === 1
									? m.local_data_lost_count()
									: m.local_data_lost_count_plural({
											count: account.lostChanges ?? 0,
										})}
							</span>
						</li>
					))}
				</ul>
				<AlertDialogFooter>
					<AlertDialogAction
						onClick={() => {
							// An unconfirmed notice simply stays open.
							for (const { accountId } of affected)
								void client.acknowledgeLostChanges(accountId).catch(() => {});
						}}
					>
						{m.local_data_lost_acknowledge()}
					</AlertDialogAction>
				</AlertDialogFooter>
			</AlertDialogContent>
		</AlertDialog>
	);
}
