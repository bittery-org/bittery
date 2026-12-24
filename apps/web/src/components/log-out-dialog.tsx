import { useRuntimeClient } from "@bittery/client-runtime/react";
import { Question } from "@bittery/ui";
import { useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { useState } from "react";
import {
	type AccountLeftovers,
	leftoverLabel,
	removeAccountFromDevice,
} from "@/lib/account-removal";
import { useI18n } from "@/providers/i18n-provider";

/**
 * Logging out of the browser removes the Account from it. A shared computer must not keep the Secret
 * Key, and the Web app has no place that shows Accounts nobody is signed in to.
 */
export function LogOutDialog({
	open,
	onOpenChange,
}: {
	open: boolean;
	onOpenChange: (open: boolean) => void;
}) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const queryClient = useQueryClient();
	const navigate = useNavigate();
	const [isRemoving, setIsRemoving] = useState(false);
	/** Outlives a closed dialog, so that the next attempt removes the same Account. */
	const [leftovers, setLeftovers] = useState<AccountLeftovers | null>(null);

	const logOut = async () => {
		const accountId = leftovers?.accountId ?? runtime.resolveAccount();
		if (accountId !== null) {
			setIsRemoving(true);
			const left = await removeAccountFromDevice(runtime, accountId);
			setIsRemoving(false);
			setLeftovers(left);
			if (left !== null) return;
		}
		onOpenChange(false);
		queryClient.clear();
		await navigate({ to: "/login" });
	};

	return (
		<Question
			open={open}
			onOpenChange={onOpenChange}
			testId="log-out-dialog"
			title={
				leftovers
					? m.nav_log_out_incomplete_title()
					: m.nav_log_out_confirm_title()
			}
			description={
				leftovers === null
					? m.nav_log_out_confirm_description()
					: leftovers.areas.length > 0
						? m.nav_log_out_incomplete_description()
						: m.nav_log_out_incomplete_refused()
			}
			cancelLabel={
				leftovers
					? m.nav_log_out_incomplete_close()
					: m.nav_log_out_confirm_cancel()
			}
			cancelTestId="log-out-cancel"
			confirmLabel={
				leftovers
					? m.nav_log_out_incomplete_retry()
					: m.nav_log_out_confirm_action()
			}
			confirmTestId="log-out-confirm"
			isDangerous
			// It stays to say what is left.
			staysOpen
			busy={isRemoving && m.nav_log_out_busy()}
			onConfirm={() => void logOut()}
		>
			{leftovers && leftovers.areas.length > 0 && (
				<ul
					className="list-disc space-y-1 pl-5 text-ink-soft"
					data-testid="log-out-incomplete-areas"
				>
					{leftovers.areas.map((area) => (
						<li key={area}>{leftoverLabel(area, m)}</li>
					))}
				</ul>
			)}
		</Question>
	);
}
