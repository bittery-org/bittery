import type { RuntimeTestMailOutcome } from "@bittery/client-runtime/client";
import { errorText, isCancelled } from "@bittery/client-runtime/presentation";
import {
	useRuntimeClient,
	useRuntimeMutation,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Avatar, Button, Paper, Row } from "@bittery/ui";
import { IconMail } from "@bittery/ui/icons";
import { useToast } from "../frame/messages";
import { useItems } from "../items/items-provider";
import { usePlatform } from "../platform";
import { useServerSendsMail } from "../runtime/use-server-meta";

const GUIDE = "https://bittery.com/docs/self-hosting/configuration#email";

/** Whether the Server sends emails, and a way to try it. */
export function MailRow() {
	const { m } = useI18n();
	const toast = useToast();
	const runtime = useRuntimeClient();
	const { accountId } = useItems();
	const { publicApi, serverUrl } = usePlatform();
	const sendsMail = useServerSendsMail(publicApi, serverUrl);
	const test = useRuntimeMutation({
		accountId: () => accountId,
		mutationFn: (account: string, signal) =>
			runtime.sendTestMail(account, { signal }),
	});
	if (sendsMail === undefined) return null;
	const problems: Record<Exclude<RuntimeTestMailOutcome, "sent">, string> = {
		notSetUp: m.admin_mail_not_set_up(),
		unreachable: m.admin_mail_test_unreachable(),
		noTls: m.admin_mail_test_no_tls(),
		signInRefused: m.admin_mail_test_sign_in_refused(),
		refused: m.admin_mail_test_refused(),
		other: m.admin_mail_test_other(),
	};
	const send = () =>
		accountId &&
		test.mutate(accountId, {
			onSuccess: (outcome) =>
				outcome === "sent"
					? toast(m.admin_mail_test_sent())
					: toast.error(problems[outcome]),
			onError: (error) => {
				if (!isCancelled(error)) toast.error(errorText(error));
			},
		});
	return (
		<Paper aria-label={m.admin_mail_title()}>
			<Row
				id="mail"
				look="tall"
				hasWideActions
				testId="admin-mail"
				picture={<Avatar sign={<IconMail />} />}
				title={m.admin_mail_title()}
				detail={
					<span className="whitespace-normal">
						{sendsMail ? m.admin_mail_set_up() : m.admin_mail_not_set_up()}
					</span>
				}
				actions={
					sendsMail ? (
						<Button
							busy={test.isPending && m.admin_mail_sending()}
							onClick={send}
							className="pointer-events-auto"
						>
							{m.admin_mail_send_test()}
						</Button>
					) : (
						<Button
							className="pointer-events-auto"
							render={
								// biome-ignore lint/a11y/useAnchorContent: the button gives it its words
								<a href={GUIDE} target="_blank" rel="noopener noreferrer" />
							}
						>
							{m.admin_mail_guide()}
						</Button>
					)
				}
			/>
		</Paper>
	);
}
