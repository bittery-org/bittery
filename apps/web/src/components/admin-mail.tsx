import type { RuntimeTestMailOutcome } from "@bittery/client-runtime/client";
import { errorText } from "@bittery/client-runtime/presentation";
import {
	useRuntimeClient,
	useRuntimeMutation,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import { Button, toast } from "@bittery/ui";
import { useServerSendsMail } from "@/hooks/use-server-sends-mail";
import { useI18n } from "@/providers/i18n-provider";

const GUIDE = "https://bittery.com/docs/self-hosting/configuration#email";

/** Tells an admin whether the Server sends mail, and lets them try it. */
export function AdminMail() {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const session = useRuntimeSession();
	const accountId = session.state === "unlocked" ? session.accountId : null;
	const sendsMail = useServerSendsMail();
	const test = useRuntimeMutation({
		accountId: (input: string) => input,
		mutationFn: (input: string, signal) =>
			runtime.sendTestMail(input, { signal }),
	});
	if (sendsMail === undefined || accountId === null) return null;

	const problems: Record<Exclude<RuntimeTestMailOutcome, "sent">, string> = {
		notSetUp: m.admin_mail_not_set_up(),
		unreachable: m.admin_mail_test_unreachable(),
		noTls: m.admin_mail_test_no_tls(),
		signInRefused: m.admin_mail_test_sign_in_refused(),
		refused: m.admin_mail_test_refused(),
		other: m.admin_mail_test_other(),
	};
	const send = () =>
		test.mutate(accountId, {
			onSuccess: (outcome) => {
				if (outcome === "sent") toast.success(m.admin_mail_test_sent());
				else toast.error(problems[outcome]);
			},
			onError: (error) => toast.error(errorText(error)),
		});

	return (
		<section
			data-testid="admin-mail"
			className="flex flex-col gap-3 rounded-lg border bg-card px-4 py-3 sm:flex-row sm:items-center sm:justify-between"
		>
			<div>
				<h2 className="font-medium text-sm">{m.admin_mail_title()}</h2>
				<p className="text-muted-foreground text-xs">
					{sendsMail ? m.admin_mail_set_up() : m.admin_mail_not_set_up()}
				</p>
			</div>
			{sendsMail ? (
				<Button
					type="button"
					size="sm"
					variant="outline"
					disabled={test.isPending}
					onClick={send}
				>
					{test.isPending ? m.admin_mail_sending() : m.admin_mail_send_test()}
				</Button>
			) : (
				<Button
					size="sm"
					variant="outline"
					render={<a href={GUIDE} target="_blank" rel="noopener noreferrer" />}
				>
					{m.admin_mail_guide()}
				</Button>
			)}
		</section>
	);
}
