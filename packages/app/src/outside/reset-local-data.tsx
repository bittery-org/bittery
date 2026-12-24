import type { LocalDataAccount } from "@bittery/client-runtime/client";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Question } from "@bittery/ui";
import { useState } from "react";
import { forgetImportsExceptOf } from "../import/import-memory";
import { quietLink } from "./outside-page";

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
			<button
				type="button"
				className={quietLink}
				disabled={busy}
				onClick={() =>
					void run("inspect", async () =>
						setAccounts(await client.inspectLocalData()),
					)
				}
			>
				{m.local_data_reset_action()}
			</button>
			{problem === "inspect" && (
				<p role="alert" className="text-danger-ink text-small">
					{m.local_data_reset_inspect_failed()}
				</p>
			)}
			<Question
				open={accounts !== undefined}
				onOpenChange={(open) => {
					if (open) return;
					setAccounts(undefined);
					setProblem(undefined);
				}}
				testId="reset-local-data-dialog"
				title={m.local_data_reset_title()}
				description={m.local_data_reset_description()}
				cancelLabel={m.local_data_reset_cancel()}
				confirmLabel={m.local_data_reset_action()}
				isDangerous
				staysOpen
				busy={busy && m.local_data_reset_running()}
				onConfirm={() =>
					void run("reset", async () => {
						await client.resetLocalData();
						// What was accepted but not sent is gone.
						forgetImportsExceptOf([]);
						onReset();
					})
				}
			>
				{losing?.length ? (
					<ul className="divide-y rounded-in bg-well text-small shadow-well">
						{losing.map((account) => (
							<li key={account.accountId} className="space-y-0.5 px-3 py-2">
								<p className="break-all font-medium">
									{account.displayIdentity?.email ?? account.accountId}
								</p>
								<p className="text-ink-soft">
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
					<p className="text-ink-soft">{m.local_data_reset_nothing_lost()}</p>
				)}
				{problem === "reset" && (
					<p role="alert" className="mt-3 text-danger-ink">
						{m.local_data_reset_failed()}
					</p>
				)}
			</Question>
		</>
	);
}
