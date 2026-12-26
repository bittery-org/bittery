import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Question, toast } from "@bittery/ui";
import { useLostWithSignOut } from "../account/unsent-changes";
import { useAttempt } from "./use-attempt";

/**
 * Ends the Session and forgets the Secret Key, but keeps the Account: nobody has proved here that it is
 * theirs. Core then says that nobody is signed in, and the page asks for everything.
 */
export function LeaveAccountQuestion({
	open,
	onOpenChange,
	accountId,
	email,
}: {
	open: boolean;
	onOpenChange: (open: boolean) => void;
	accountId: string | null;
	email: string;
}) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const leaving = useAttempt();
	const lost = useLostWithSignOut();
	return (
		<Question
			open={open}
			onOpenChange={onOpenChange}
			testId="leave-account-question"
			title={m.unlock_leave_title()}
			description={m.unlock_leave_text({ email })}
			cancelLabel={m.cancel()}
			confirmLabel={m.unlock_leave_action()}
			busy={leaving.isRunning && m.unlock_leave_busy()}
			staysOpen
			onConfirm={() =>
				void leaving.run(async () => {
					try {
						if (accountId !== null) await runtime.signOut(accountId);
						runtime.selectAccount(null);
						onOpenChange(false);
					} catch {
						toast.error(m.unlock_leave_failed());
					}
				})
			}
		>
			{lost && (
				<p className="text-pretty font-medium" data-testid="sign-out-loses">
					{lost}
				</p>
			)}
		</Question>
	);
}
