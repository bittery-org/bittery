import { deriveActiveAccountDisplayIdentity } from "@bittery/client-runtime/presentation";
import {
	useRuntimeClient,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, Menu, MenuContent, MenuTrigger } from "@bittery/ui";
import { IconCircleAlert, IconRefresh } from "@bittery/ui/icons";
import { useNavigate } from "@tanstack/react-router";
import { type ReactNode, useEffect, useEffectEvent, useState } from "react";
import { whyGivenUp } from "../account/given-up";
import { OtherAccounts } from "../account/other-accounts";
import { useForgottenNotes } from "../start/account-notes";
import { useAccountServer } from "./account-server";
import { MessagePage } from "./message-page";
import { quietLink, WaitingPage } from "./outside-page";
import { SignInSteps } from "./sign-in-steps";
import { SilentServerPage } from "./silent-server-page";
import { UnlockPage } from "./unlock-page";
import { useSignUpIsOpen } from "./use-sign-up-is-open";

/** The way in: with the master password if this Device knows the Account, with everything if not. */
export function LoginPage({
	returnTo = "/vaults",
	onAddAccount,
}: {
	/** The page somebody asked for. */
	returnTo?: string;
	/** Leads to the sign-in for one more Account, if this app keeps several. */
	onAddAccount?: () => void;
}) {
	const { state, accountId } = useRuntimeSession();
	const navigate = useNavigate();
	useForgottenNotes();
	const givenUp = useGivenUp();
	// What let somebody in stays until the next page is there.
	const [shown, setShown] = useState(state);
	if (state !== "unlocked" && state !== shown) setShown(state);

	// `href` keeps the search parameters of the requested page.
	const open = () => void navigate({ href: returnTo, replace: true });
	const openAtOnce = useEffectEvent(open);
	// It does not matter who has opened the Account. The browser extension can do it as well.
	const isOpen =
		state === "unlocked" && (shown === "unlocked" || shown === "locked");
	useEffect(() => {
		if (isOpen) openAtOnce();
	}, [isOpen]);

	if (shown === "locked")
		return (
			// Another Account begins with an empty field.
			<UnlockPage key={accountId} onAddAccount={onAddAccount} />
		);
	if (shown === "loading" || shown === "unlocked") return <WaitingPage />;
	if (shown === "unavailable") return <StoppedPage />;
	return (
		<SignIn
			{...givenUp}
			returnTo={returnTo}
			onOpen={open}
			others={
				onAddAccount && <StillHere onAddAccount={onAddAccount} onOpen={open} />
			}
		/>
	);
}

/** The Account on the page has ended. Whoever has others here goes on with one of them. */
function StillHere({
	onAddAccount,
	onOpen,
}: {
	onAddAccount: () => void;
	onOpen: () => void;
}) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const { accounts, accountId } = useRuntimeSession();
	const isThere = accounts.some((account) => account.accountId !== accountId);
	return (
		isThere && (
			<Menu>
				<MenuTrigger data-testid="use-different-account" className={quietLink}>
					{m.unlock_other_account()}
				</MenuTrigger>
				<MenuContent align="start">
					<OtherAccounts
						onAdd={onAddAccount}
						onChoose={(choose) => {
							choose();
							// Nobody has to open that one any more.
							if (runtime.session().getSnapshot().state === "unlocked")
								onOpen();
						}}
					/>
				</MenuContent>
			</Menu>
		)
	);
}

/** Another Device or the Team ended this one. The person did nothing here, so the page says what happened. */
function useGivenUp() {
	const { m } = useI18n();
	const session = useRuntimeSession();
	const reason = whyGivenUp(session);
	if (!reason) return {};
	// Nobody signs in to that one again, so the field stays empty.
	if (reason === "accountDeleted")
		return {
			why: { title: m.gone_account_title(), text: m.gone_account_text() },
		};
	return {
		email: deriveActiveAccountDisplayIdentity(session)?.email,
		why:
			reason === "deviceSignedOut"
				? { title: m.signed_out_title(), text: m.signed_out_text() }
				: { title: m.left_team_title(), text: m.left_team_text() },
	};
}

/** One more Account beside the ones that are here already. */
export function AddAccountPage() {
	const navigate = useNavigate();
	return (
		<SignIn
			returnTo="/vaults"
			onOpen={() => void navigate({ to: "/vaults", replace: true })}
		/>
	);
}

/** What does the work did not start, or is gone. Only a new page gets another one. */
function StoppedPage() {
	const { m } = useI18n();
	return (
		<MessagePage
			sign={<IconCircleAlert />}
			title={m.outside_stopped_title()}
			text={m.outside_stopped_text()}
		>
			<Button
				variant="main"
				size="wide"
				onClick={() => window.location.reload()}
			>
				<IconRefresh />
				{m.outside_stopped_action()}
			</Button>
		</MessagePage>
	);
}

/** On a new Server nobody can sign in yet. Its first person begins with an Account. */
function SignIn({
	returnTo,
	onOpen,
	...given
}: {
	email?: string;
	why?: { title: string; text: string };
	others?: ReactNode;
	returnTo: string;
	onOpen: () => void;
}) {
	const { url } = useAccountServer();
	const signUp = useSignUpIsOpen();
	const navigate = useNavigate();
	useEffect(() => {
		if (signUp.isOpen)
			void navigate({
				to: "/signup",
				search: returnTo === "/vaults" ? {} : { redirect: returnTo },
				replace: true,
			});
	}, [signUp.isOpen, navigate, returnTo]);

	if (signUp.isSilent)
		return (
			<SilentServerPage onRetry={signUp.askAgain} isRetrying={signUp.isAsking}>
				{given.others}
			</SilentServerPage>
		);
	if (signUp.isOpen !== false) return <WaitingPage />;
	return <SignInSteps key={url} {...given} onOpen={onOpen} />;
}
