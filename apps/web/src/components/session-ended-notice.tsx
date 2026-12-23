import { RuntimeRequestError } from "@bittery/client-runtime/client";
import { errorText } from "@bittery/client-runtime/presentation";
import {
	useRuntimeClient,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import {
	Button,
	Dialog,
	DialogContent,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
	Label,
	toast,
} from "@bittery/ui";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useRouter } from "@tanstack/react-router";
import { useState } from "react";
import { SecretInput } from "@/components/secret-input";
import { useI18n } from "@/providers/i18n-provider";

const rejection = (error: Error) =>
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
	const [asking, setAsking] = useState(false);
	const ended =
		session.state === "unlocked" &&
		session.waitingReason === "reauthenticationRequired";
	const unlock = useMutation({
		mutationFn: async (masterPassword: string) => {
			if (session.accountId === null) return;
			await client.quickUnlock({
				accountId: session.accountId,
				masterPassword,
			});
		},
		onSuccess: () => {
			setAsking(false);
			// What the Server refused in the meantime can be read again.
			void queryClient.invalidateQueries();
		},
		onError: (error) => {
			if (rejection(error) !== "ACCOUNT_DELETED") return;
			// Nothing is left to go on with. The guard of the app leads to the sign-in.
			toast.error(errorText(error));
			queryClient.clear();
			void router.invalidate();
		},
	});

	return (
		<>
			<div
				data-testid="session-ended-notice"
				className={
					ended
						? "flex min-h-11 shrink-0 flex-wrap items-center gap-x-3 gap-y-2 border-b bg-warning/10 py-1.5 pr-3 pl-14 text-sm"
						: undefined
				}
			>
				{/* Always there and never hidden, so a screen reader announces the text when it comes. */}
				<p role="status" className="min-w-0 flex-1 basis-56">
					{ended ? m.session_ended_notice() : null}
				</p>
				{ended && (
					<Button
						size="sm"
						variant="outline"
						onClick={() => {
							unlock.reset();
							setAsking(true);
						}}
					>
						{m.session_ended_action()}
					</Button>
				)}
			</div>
			<Dialog
				open={asking}
				onOpenChange={(open) => {
					if (!unlock.isPending) setAsking(open);
				}}
			>
				<DialogContent data-testid="session-ended-dialog">
					<form
						className="grid gap-4"
						onSubmit={(event) => {
							event.preventDefault();
							const data = new FormData(event.currentTarget);
							unlock.mutate(String(data.get("masterPassword")));
						}}
					>
						<DialogHeader>
							<DialogTitle>{m.session_ended_dialog_title()}</DialogTitle>
							<DialogDescription>
								{m.session_ended_dialog_description()}
							</DialogDescription>
						</DialogHeader>
						<div className="grid gap-2">
							<Label htmlFor="session-ended-password">
								{m.auth_signin_label_password()}
							</Label>
							<SecretInput
								label={m.auth_signin_label_password()}
								id="session-ended-password"
								name="masterPassword"
								autoComplete="current-password"
								autoFocus
								required
							/>
							{unlock.isError && (
								<p role="alert" className="text-destructive text-sm">
									{rejection(unlock.error) === "CREDENTIALS_REJECTED"
										? m.session_ended_error_rejected()
										: errorText(unlock.error)}
								</p>
							)}
						</div>
						<DialogFooter>
							<Button type="submit" disabled={unlock.isPending}>
								{unlock.isPending
									? m.session_ended_dialog_busy()
									: m.session_ended_dialog_submit()}
							</Button>
						</DialogFooter>
					</form>
				</DialogContent>
			</Dialog>
		</>
	);
}
