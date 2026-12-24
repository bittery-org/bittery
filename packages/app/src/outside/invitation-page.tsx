import { isApiErrorStatus } from "@bittery/api-contract";
import type { RuntimeSessionSnapshot } from "@bittery/client-runtime/client";
import {
	deriveActiveAccountDisplayIdentity,
	errorText,
} from "@bittery/client-runtime/presentation";
import {
	useRuntimeClient,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import { formatDate } from "@bittery/i18n/format/browser";
import { useI18n } from "@bittery/i18n/react";
import { Avatar, Button, toast } from "@bittery/ui";
import {
	IconCheck,
	IconCircleAlert,
	IconTimer,
	IconUsers,
	IconX,
} from "@bittery/ui/icons";
import { useMutation, useQuery } from "@tanstack/react-query";
import { Link, useNavigate } from "@tanstack/react-router";
import { type ReactNode, useState } from "react";
import { useAnswerInvitation } from "../runtime/use-answer-invitation";
import { useAccountServer } from "./account-server";
import { LeaveAccountQuestion } from "./leave-account-question";
import { MessagePage } from "./message-page";
import {
	OutsidePage,
	PageHead,
	QuietLinks,
	quietLink,
	SmallPrint,
	WaitingPage,
} from "./outside-page";
import { SIGN_IN_STEPS, SignInSteps } from "./sign-in-steps";
import { INVITED_SIGN_UP_STEPS, InvitedSignUp } from "./sign-up-steps";
import { SilentServerPage } from "./silent-server-page";
import { UnlockPage } from "./unlock-page";
import { useLeaveClosedServer } from "./use-sign-up-is-open";
import { useStep } from "./use-step";

const isSameEmail = (left: string, right: string) =>
	left.trim().toLowerCase() === right.trim().toLowerCase();

/** The address of the Account in use here, if the Invitation is for another one. */
export function otherAccountEmail(
	session: RuntimeSessionSnapshot,
	invited: string,
): string | null {
	// Nobody uses an Account that is signed out, so its owner may sign in or up right away.
	if (session.state !== "unlocked" && session.state !== "locked") return null;
	const current = deriveActiveAccountDisplayIdentity(session)?.email;
	return current && !isSameEmail(current, invited) ? current : null;
}

const STEPS = ["question", ...SIGN_IN_STEPS, ...INVITED_SIGN_UP_STEPS] as const;

/**
 * Everybody with the link can read this page. So it names who invites and the Team, and says nothing
 * about other people or Vaults.
 */
export function InvitationPage({ token }: { token: string }) {
	const { m } = useI18n();
	const navigate = useNavigate();
	const session = useRuntimeSession();
	const { api, url } = useAccountServer();
	const { step, goTo, goBack } = useStep(STEPS, () => true);
	const isSignedIn = session.state === "unlocked" && session.accountId !== null;

	// The link itself is the permission to read this, so it needs no Session.
	const query = useQuery({
		queryKey: ["api", "v1", "public", "invitations", url, token],
		queryFn: async () => (await api.teams.invitations.public(token)).data,
		retry: false,
		networkMode: "always",
		meta: { showsOwnError: true },
	});
	const invitation = query.data;
	const isClosed = useLeaveClosedServer(query.error);
	const answer = useAnswerInvitation((given) => {
		if (given === null) void query.refetch();
		else void navigate({ to: given === "accepted" ? "/team" : "/vaults" });
	}, token);
	// Whoever has no Account can still say no.
	const refusal = useMutation({
		mutationFn: () => api.teams.invitations.declinePublic(token),
		networkMode: "always",
		onError: (error) => toast.error(errorText(error)),
		onSettled: () => query.refetch(),
	});

	// Before everything else: the Account opens before its signup has left this page, and it is the
	// signup that accepts the Invitation.
	if (invitation && INVITED_SIGN_UP_STEPS.some((each) => each === step))
		return (
			<InvitedSignUp
				email={invitation.email}
				invitedBy={invitation.invitedByName}
				invitationToken={token}
				onBack={goBack}
				onOpen={() => void navigate({ to: "/team", replace: true })}
				onSignIn={() => goTo("email")}
			/>
		);
	if (session.state === "loading" || query.isLoading || isClosed)
		return <WaitingPage />;
	if (!invitation)
		return isApiErrorStatus(query.error, 404) ||
			isApiErrorStatus(query.error, 400) ? (
			<EndedPage
				sign={<IconCircleAlert />}
				title={m.invite_gone_title()}
				text={m.invite_gone_text()}
				isSignedIn={isSignedIn}
			/>
		) : (
			// A link that could not be read says nothing about the Invitation.
			<SilentServerPage
				onRetry={() => void query.refetch()}
				isRetrying={query.isFetching}
			/>
		);

	const name = invitation.invitedByName;
	switch (invitation.status) {
		case "expired":
			return (
				<EndedPage
					sign={<IconTimer />}
					title={m.invite_expired_title()}
					text={m.invite_expired_text({ name })}
					isSignedIn={isSignedIn}
				/>
			);
		case "accepted":
			return (
				<EndedPage
					sign={<IconCheck />}
					title={m.invite_accepted_title()}
					text={m.invite_accepted_text({ name })}
					isSignedIn={isSignedIn}
				/>
			);
		case "declined":
			return (
				<EndedPage
					sign={<IconX />}
					title={m.invite_declined_title()}
					text={m.invite_declined_text({ name })}
					isSignedIn={isSignedIn}
				/>
			);
	}

	const current = otherAccountEmail(session, invitation.email);
	if (current !== null)
		return (
			<OtherAccountPage
				accountId={session.accountId}
				current={current}
				invited={invitation.email}
			/>
		);
	if (session.state === "locked")
		return <UnlockPage said={m.unlock_for_invitation({ name })} />;
	if (!isSignedIn && SIGN_IN_STEPS.some((each) => each === step))
		return <SignInSteps email={invitation.email} onBack={goBack} />;

	return (
		<OutsidePage>
			<Avatar name={name} className="mb-4 size-9 text-[0.75rem]" />
			<PageHead title={m.invite_title({ name })} hasFocus>
				{m.invite_text({ team: invitation.teamName })}
			</PageHead>
			<Button
				variant="main"
				size="wide"
				busy={answer.isPending && m.invite_accept_busy()}
				onClick={() =>
					isSignedIn ? answer.accept(invitation.id) : goTo("person")
				}
			>
				{m.invite_accept()}
			</Button>
			<QuietLinks>
				<button
					type="button"
					disabled={answer.isPending || refusal.isPending}
					onClick={() =>
						isSignedIn ? answer.decline(invitation.id) : refusal.mutate()
					}
					className={quietLink}
				>
					{m.invite_decline()}
				</button>
				{!isSignedIn && (
					<button
						type="button"
						onClick={() => goTo("email")}
						className={quietLink}
					>
						{m.invite_have_account()}
					</button>
				)}
			</QuietLinks>
			<SmallPrint>
				{m.invite_until({
					date: formatDate(new Date(invitation.expiresAt), {
						day: "numeric",
						month: "long",
					}),
				})}
			</SmallPrint>
		</OutsidePage>
	);
}

/** There is nothing left to answer. */
function EndedPage({
	isSignedIn,
	...message
}: {
	sign: ReactNode;
	title: string;
	text: string;
	isSignedIn: boolean;
}) {
	const { m } = useI18n();
	return (
		<MessagePage {...message}>
			<Button
				size="wide"
				render={<Link to={isSignedIn ? "/vaults" : "/login"} />}
			>
				{isSignedIn ? m.invite_to_app() : m.invite_to_sign_in()}
			</Button>
		</MessagePage>
	);
}

function OtherAccountPage({
	accountId,
	current,
	invited,
}: {
	accountId: string | null;
	current: string;
	invited: string;
}) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const { accounts } = useRuntimeSession();
	const [isLeaving, setIsLeaving] = useState(false);
	const known = accounts.find((account) =>
		isSameEmail(account.displayIdentity?.email ?? "", invited),
	);
	return (
		<MessagePage
			sign={<IconUsers />}
			title={m.invite_other_title()}
			text={m.invite_other_text({ invited, current })}
		>
			<Button
				variant="main"
				size="wide"
				onClick={() =>
					known ? runtime.selectAccount(known.accountId) : setIsLeaving(true)
				}
			>
				{m.unlock_leave_action()}
			</Button>
			<QuietLinks>
				<Link to="/vaults" className={quietLink}>
					{m.invite_to_app()}
				</Link>
			</QuietLinks>
			<LeaveAccountQuestion
				open={isLeaving}
				onOpenChange={setIsLeaving}
				accountId={accountId}
				email={current}
			/>
		</MessagePage>
	);
}
