import { useRuntimeSession } from "@bittery/client-runtime/react";
import { useNavigate } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { useAccountServer } from "./account-server";
import { WaitingPage } from "./outside-page";
import { SignInSteps } from "./sign-in-steps";
import { SilentServerPage } from "./silent-server-page";
import { UnlockPage } from "./unlock-page";
import { useSignUpIsOpen } from "./use-sign-up-is-open";

/** The way in: with the master password if this Device knows the Account, with everything if not. */
export function LoginPage({
	returnTo = "/vaults",
}: {
	/** The page somebody asked for. */
	returnTo?: string;
}) {
	const { state } = useRuntimeSession();
	const navigate = useNavigate();
	// What let somebody in stays until the next page is there.
	const [shown, setShown] = useState(state);
	if (state !== "unlocked" && state !== shown) setShown(state);

	useEffect(() => {
		// `href` keeps the search parameters of the requested page.
		if (state === "unlocked") void navigate({ href: returnTo, replace: true });
	}, [state, navigate, returnTo]);

	if (shown === "locked") return <UnlockPage />;
	if (shown === "loading" || shown === "unlocked") return <WaitingPage />;
	return <SignIn returnTo={returnTo} />;
}

/** On a new Server nobody can sign in yet. Its first person begins with an Account. */
function SignIn({ returnTo }: { returnTo: string }) {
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
			<SilentServerPage
				onRetry={signUp.askAgain}
				isRetrying={signUp.isAsking}
			/>
		);
	if (signUp.isOpen !== false) return <WaitingPage />;
	return <SignInSteps key={url} />;
}
