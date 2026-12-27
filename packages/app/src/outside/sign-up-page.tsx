import { errorText } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, toast } from "@bittery/ui";
import { IconFingerprint, IconMail } from "@bittery/ui/icons";
import { Link, useNavigate } from "@tanstack/react-router";
import { useEffect, useEffectEvent, useState } from "react";
import { useBiometrics, wayOf } from "../account/biometrics";
import { isLocalServer } from "../local-server";
import { useAccountServer } from "./account-server";
import { MessagePage } from "./message-page";
import { QuietLinks, quietLink, WaitingPage } from "./outside-page";
import { FirstSignUp } from "./sign-up-steps";
import { SilentServerPage } from "./silent-server-page";
import { useAttempt } from "./use-attempt";
import { useSignUpIsOpen } from "./use-sign-up-is-open";

/** Without an Invitation only the first person on a Server gets an Account. */
export function SignUpPage({ returnTo = "/vaults" }: { returnTo?: string }) {
	const { m } = useI18n();
	const navigate = useNavigate();
	const signUp = useSignUpIsOpen();
	const { url, askAgain } = useAccountServer();
	const local = isLocalServer(url);
	const [created, setCreated] = useState<string>();
	const open = () => void navigate({ href: returnTo, replace: true });

	// Leave the password and the kit behind before asking about biometric unlock.
	if (created) return <OfferBiometrics accountId={created} onOpen={open} />;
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
			onOpen={local ? setCreated : open}
			onBack={
				local && askAgain
					? () => {
							askAgain();
							void navigate({ to: "/login", search: true, replace: true });
						}
					: undefined
			}
			onSignIn={() => {
				signUp.onCreated();
				void navigate({ to: "/login" });
			}}
		/>
	);
}

function OfferBiometrics({
	accountId,
	onOpen,
}: {
	accountId: string;
	onOpen: () => void;
}) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const { data, isPending } = useBiometrics();
	const turningOn = useAttempt();
	const available = data?.hardware.hasHardware && data.hardware.isEnrolled;
	const skip = useEffectEvent(onOpen);
	useEffect(() => {
		if (!isPending && !available) skip();
	}, [available, isPending]);

	if (!available) return <WaitingPage />;
	const way = wayOf(data.hardware, m);
	return (
		<MessagePage
			sign={<IconFingerprint />}
			title={m.sign_up_done()}
			text={m.desktop_setup_biometrics({ way })}
		>
			<Button
				variant="main"
				size="wide"
				busy={turningOn.isRunning && m.saving()}
				onClick={() =>
					turningOn.run(async () => {
						try {
							await runtime.setBiometricEnabled(accountId, true);
							onOpen();
						} catch (error) {
							toast.error(errorText(error));
						}
					})
				}
			>
				{m.biometric_unlock({ way })}
			</Button>
			<QuietLinks>
				<button
					type="button"
					className={quietLink}
					disabled={turningOn.isRunning}
					onClick={onOpen}
				>
					{m.later()}
				</button>
			</QuietLinks>
		</MessagePage>
	);
}
