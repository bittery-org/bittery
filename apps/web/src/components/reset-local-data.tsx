import type { LocalDataAccount } from "@bittery/client-runtime/client";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import {
	AlertDialog,
	AlertDialogCancel,
	AlertDialogContent,
	AlertDialogDescription,
	AlertDialogFooter,
	AlertDialogHeader,
	AlertDialogTitle,
	Button,
} from "@bittery/ui";
import { useState } from "react";
import { useI18n } from "@/providers/i18n-provider";

type Problem = "inspect" | "reset";

/** Core deletes and counts. This only shows what a reset costs and asks once. */
export function ResetLocalData({ onReset }: { onReset: () => void }) {
	const { m } = useI18n();
	const client = useRuntimeClient();
	const [accounts, setAccounts] = useState<readonly LocalDataAccount[]>();
	const [busy, setBusy] = useState(false);
	const [problem, setProblem] = useState<Problem>();

	const run = async (kind: Problem, action: () => Promise<void>) => {
		setBusy(true);
		setProblem(undefined);
		try {
			await action();
		} catch {
			setProblem(kind);
		} finally {
			setBusy(false);
		}
	};
	const losing = accounts?.filter((account) => account.unsentChanges !== 0);

	return (
		<>
			<Button
				variant="outline"
				disabled={busy}
				onClick={() =>
					void run("inspect", async () =>
						setAccounts(await client.inspectLocalData()),
					)
				}
			>
				{m.local_data_reset_action()}
			</Button>
			{problem === "inspect" && (
				<p role="alert" className="w-full text-destructive text-sm">
					{m.local_data_reset_inspect_failed()}
				</p>
			)}
			<AlertDialog
				open={accounts !== undefined}
				onOpenChange={(open) => {
					if (open || busy) return;
					setAccounts(undefined);
					setProblem(undefined);
				}}
			>
				<AlertDialogContent data-testid="reset-local-data-dialog">
					<AlertDialogHeader>
						<AlertDialogTitle>{m.local_data_reset_title()}</AlertDialogTitle>
						<AlertDialogDescription>
							{m.local_data_reset_description()}
						</AlertDialogDescription>
					</AlertDialogHeader>
					{losing?.length ? (
						<ul className="divide-y rounded-lg border bg-card text-sm">
							{losing.map((account) => (
								<li key={account.accountId} className="space-y-0.5 px-3 py-2">
									<p className="break-all font-medium">
										{account.displayIdentity?.email ?? account.accountId}
									</p>
									<p className="text-muted-foreground">
										{account.unsentChanges === null
											? m.local_data_reset_unsent_unknown()
											: account.unsentChanges === 1
												? m.local_data_reset_unsent()
												: m.local_data_reset_unsent_plural({
														count: account.unsentChanges,
													})}
									</p>
								</li>
							))}
						</ul>
					) : (
						<p className="text-muted-foreground text-sm">
							{m.local_data_reset_nothing_lost()}
						</p>
					)}
					{problem === "reset" && (
						<p role="alert" className="text-destructive text-sm">
							{m.local_data_reset_failed()}
						</p>
					)}
					<AlertDialogFooter>
						<AlertDialogCancel disabled={busy}>
							{m.local_data_reset_cancel()}
						</AlertDialogCancel>
						<Button
							variant="destructive"
							disabled={busy}
							onClick={() =>
								void run("reset", async () => {
									await client.resetLocalData();
									onReset();
								})
							}
						>
							{busy
								? m.local_data_reset_running()
								: m.local_data_reset_action()}
						</Button>
					</AlertDialogFooter>
				</AlertDialogContent>
			</AlertDialog>
		</>
	);
}
