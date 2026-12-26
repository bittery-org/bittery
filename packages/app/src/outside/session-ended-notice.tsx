import { RuntimeRequestError } from "@bittery/client-runtime/client";
import { errorText, isCancelled } from "@bittery/client-runtime/presentation";
import {
	useRuntimeClient,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	cn,
	Dialog,
	DialogContent,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
	Field,
	noticeLook,
	SecretInput,
	toast,
} from "@bittery/ui";
import { useQueryClient } from "@tanstack/react-query";
import { useRouter } from "@tanstack/react-router";
import { useState } from "react";
import { useAttempt } from "./use-attempt";

const rejection = (error: unknown) =>
	error instanceof RuntimeRequestError ? error.code : undefined;

/**
 * Says that changes wait on this device, and lets the person go on without leaving the page.
 *
 * Core stops sending when the Server ends the Session, and keeps the Account open.
 */
export function SessionEndedNotice() {
	const { m } = useI18n();
	const client = useRuntimeClient();
	const session = useRuntimeSession();
	const queryClient = useQueryClient();
	const router = useRouter();
	const [isAsking, setIsAsking] = useState(false);
	const [masterPassword, setMasterPassword] = useState("");
	const [error, setError] = useState<string>();
	const unlocking = useAttempt();
	const ended =
		session.state === "unlocked" &&
		session.waitingReason === "reauthenticationRequired";

	const ask = (isOpen: boolean) => {
		if (unlocking.isRunning) return;
		setIsAsking(isOpen);
		setMasterPassword("");
		setError(undefined);
	};
	const unlock = () =>
		unlocking.run(async () => {
			if (session.accountId === null) return;
			if (masterPassword === "") return setError(m.master_password_missing());
			try {
				await client.quickUnlock({
					accountId: session.accountId,
					masterPassword,
				});
				setIsAsking(false);
				setMasterPassword("");
				// What the Server refused in the meantime can be read again.
				void queryClient.invalidateQueries();
			} catch (cause) {
				// A lock was faster, and the page is about to leave.
				if (isCancelled(cause)) return;
				setError(
					rejection(cause) === "CREDENTIALS_REJECTED"
						? m.session_ended_error_rejected()
						: errorText(cause),
				);
				if (
					!["ACCOUNT_DELETED", "ACCOUNT_LOCKED"].includes(
						rejection(cause) ?? "",
					)
				)
					return;
				// Nothing is left to go on with. The guard of the app leads to the sign-in.
				toast.error(errorText(cause));
				queryClient.clear();
				void router.invalidate();
			}
		});

	return (
		<>
			<div
				data-testid="session-ended-notice"
				className={cn(ended && noticeLook)}
			>
				{/* Always there and never hidden, so a screen reader announces the text when it comes. */}
				<p role="status" className="min-w-0 flex-1 basis-56">
					{ended ? m.session_ended_notice() : null}
				</p>
				{ended && (
					<Button onClick={() => ask(true)}>{m.session_ended_action()}</Button>
				)}
			</div>
			<Dialog open={isAsking} onOpenChange={ask}>
				<DialogContent data-testid="session-ended-dialog">
					<form
						method="post"
						noValidate
						className="contents"
						onSubmit={(event) => {
							event.preventDefault();
							void unlock();
						}}
					>
						<DialogHeader>
							<DialogTitle>{m.session_ended_dialog_title()}</DialogTitle>
							<DialogDescription>
								{m.session_ended_dialog_description()}
							</DialogDescription>
						</DialogHeader>
						<Field label={m.master_password()} error={error}>
							<SecretInput
								id="session-ended-password"
								autoComplete="current-password"
								autoFocus
								value={masterPassword}
								onValueChange={(next) => {
									setError(undefined);
									setMasterPassword(next);
								}}
							/>
						</Field>
						<DialogFooter>
							<Button
								variant="main"
								type="submit"
								busy={unlocking.isRunning && m.session_ended_dialog_busy()}
							>
								{m.session_ended_dialog_submit()}
							</Button>
						</DialogFooter>
					</form>
				</DialogContent>
			</Dialog>
		</>
	);
}
