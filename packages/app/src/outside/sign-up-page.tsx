import { useI18n } from "@bittery/i18n/react";
import { Button } from "@bittery/ui";
import { IconMail } from "@bittery/ui/icons";
import { Link, useNavigate } from "@tanstack/react-router";
import { MessagePage } from "./message-page";
import { WaitingPage } from "./outside-page";
import { FirstSignUp } from "./sign-up-steps";
import { SilentServerPage } from "./silent-server-page";
import { useSignUpIsOpen } from "./use-sign-up-is-open";

/** Without an Invitation only the first person on a Server gets an Account. */
export function SignUpPage({ returnTo = "/vaults" }: { returnTo?: string }) {
	const { m } = useI18n();
	const navigate = useNavigate();
	const signUp = useSignUpIsOpen();

	if (signUp.isSilent)
		return (
			<SilentServerPage
				onRetry={signUp.askAgain}
				isRetrying={signUp.isAsking}
			/>
		);
	if (signUp.isOpen === undefined) return <WaitingPage />;
	if (!signUp.isOpen)
		return (
			<MessagePage
				sign={<IconMail />}
				title={m.sign_up_closed_title()}
				text={m.sign_up_closed_text()}
			>
				<Button variant="main" size="wide" render={<Link to="/login" />}>
					{m.invite_to_sign_in()}
				</Button>
			</MessagePage>
		);
	return (
		<FirstSignUp
			onOpen={() => void navigate({ href: returnTo, replace: true })}
			onSignIn={() => void navigate({ to: "/login" })}
		/>
	);
}
