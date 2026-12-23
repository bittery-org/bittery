import { isApiErrorStatus } from "@bittery/api-contract";
import type { RuntimeSessionSnapshot } from "@bittery/client-runtime/client";
import { errorText } from "@bittery/client-runtime/presentation";
import {
	useRuntimeClient,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import { m as messages } from "@bittery/i18n/paraglide/messages";
import {
	createApiClientForServer,
	getDefaultServerUrl,
} from "@bittery/shared/api-client-factory";
import { Button, cn, toast } from "@bittery/ui";
import {
	IconCircleAlert as AlertCircle,
	IconCheck as Check,
	IconClock as Clock,
	IconLoaderCircle as Loader2,
	IconUsers as Users,
	IconX as X,
} from "@bittery/ui/icons";
import { useIsMutating, useMutation, useQuery } from "@tanstack/react-query";
import { createFileRoute, Link, useNavigate } from "@tanstack/react-router";
import {
	type ComponentType,
	type ReactNode,
	useEffect,
	useRef,
	useState,
} from "react";
import SignInForm from "@/components/sign-in-form";
import SignUpForm from "@/components/sign-up-form";
import { useAnswerInvitation } from "@/hooks/use-answer-invitation";
import { SIGNUP_MUTATION_KEY } from "@/hooks/use-signup-form";
import { signOutAccount } from "@/lib/sign-out-account";
import { useI18n } from "@/providers/i18n-provider";

export const Route = createFileRoute("/_auth/invite/$token")({
	component: InvitationPage,
	head: () => ({
		meta: [{ title: messages.auth_invite_meta_title() }],
	}),
});

type InviteMessageCatalog = ReturnType<typeof useI18n>["m"];

export type InvitationSessionMode =
	"loading" | "signedIn" | "locked" | "signedOut" | "signIn";

export function invitationSessionMode(
	session: RuntimeSessionSnapshot,
): InvitationSessionMode {
	if (session.state === "loading") return "loading";
	if (session.state === "unlocked")
		return session.accountId === null ? "signIn" : "signedIn";
	if (session.state === "locked") return "locked";
	if (session.state === "signedOut") return "signedOut";
	return "signIn";
}

export function invitationAuthView(
	sessionMode: InvitationSessionMode,
	selectedView: "signup" | "signin" | null,
): "signup" | "signin" {
	return selectedView ?? (sessionMode === "signedOut" ? "signup" : "signin");
}

function getInvitationRoleLabel(role: string, m: InviteMessageCatalog): string {
	switch (role) {
		case "owner":
			return m.team_role_owner();
		case "admin":
			return m.team_role_admin();
		case "member":
			return m.team_role_member();
		default:
			return role;
	}
}

function getInvitationStatusLabel(
	status: string,
	m: InviteMessageCatalog,
): string {
	switch (status) {
		case "accepted":
			return m.auth_invite_status_accepted();
		case "declined":
			return m.auth_invite_status_declined();
		case "expired":
			return m.auth_invite_status_expired();
		case "canceled":
			return m.auth_invite_status_canceled();
		case "pending":
			return m.auth_invite_status_pending();
		default:
			return status;
	}
}

/** The address of the Account this browser is using, when the Invitation is for another one. */
export function otherAccountEmail(
	session: RuntimeSessionSnapshot,
	invitedEmail: string,
): string | null {
	if (session.state !== "unlocked" && session.state !== "locked") return null;
	const current = session.accounts.find(
		(account) => account.accountId === session.accountId,
	)?.displayIdentity?.email;
	return current && !isSameEmail(current, invitedEmail) ? current : null;
}

function isSameEmail(left: string, right: string): boolean {
	return left.trim().toLowerCase() === right.trim().toLowerCase();
}

function InvitationPage() {
	const { token } = Route.useParams();
	const navigate = useNavigate();
	const runtime = useRuntimeClient();
	const session = useRuntimeSession();
	const { m } = useI18n();
	const sessionMode = invitationSessionMode(session);
	const [view, setView] = useState<"signup" | "signin" | null>(null);
	// The Account opens before its signup has left this page, and the signup accepts the Invitation.
	const signingUp = useIsMutating({ mutationKey: SIGNUP_MUTATION_KEY }) > 0;

	// The link itself is the permission to read this, so it needs no Session.
	const invitationQuery = useQuery({
		queryKey: ["api", "v1", "public", "invitations", token],
		queryFn: async () =>
			(
				await createApiClientForServer(getDefaultServerUrl(), undefined, {
					clientPlatform: "web",
				}).teams.invitations.public(token)
			).data,
		retry: (failures, error) => !isApiErrorStatus(error, 404) && failures < 3,
		meta: { showsOwnError: true },
	});
	const invitation = invitationQuery.data;

	const answer = useAnswerInvitation((answered) => {
		if (answered === null) void invitationQuery.refetch();
		else navigate({ to: answered === "accepted" ? "/team" : "/home" });
	});

	const switchAccount = useMutation({
		mutationFn: async (invitedEmail: string) => {
			const invited = session.accounts.find((account) =>
				isSameEmail(account.displayIdentity?.email ?? "", invitedEmail),
			);
			if (invited) runtime.selectAccount(invited.accountId);
			else if (session.accountId)
				await signOutAccount(runtime, session.accountId);
		},
		onError: (error) => toast.error(errorText(error)),
	});

	const authForm = (form: "signup" | "signin") => (
		<div className="w-full">
			{form === "signup" ? (
				<SignUpForm
					onSwitchToSignIn={() => setView("signin")}
					invitationToken={token}
					redirectTo={`/invite/${token}`}
				/>
			) : (
				<SignInForm
					onSwitchToSignUp={() => setView("signup")}
					redirectTo={`/invite/${token}`}
				/>
			)}
		</div>
	);

	if (signingUp) return authForm("signup");

	if (sessionMode === "loading" || invitationQuery.isLoading) {
		return (
			<div
				role="status"
				className="flex w-full flex-col items-center justify-center py-12"
			>
				<Loader2 className="h-8 w-8 animate-spin text-primary" />
				<p className="mt-4 text-muted-foreground text-sm">
					{sessionMode === "loading"
						? m.auth_invite_loading_auth()
						: m.auth_invite_loading_invitation()}
				</p>
			</div>
		);
	}

	// A link that could not be read says nothing about the Invitation.
	if (!invitation && !isApiErrorStatus(invitationQuery.error, 404)) {
		return (
			<Notice
				icon={AlertCircle}
				tone="error"
				title={m.server_read_failed_title()}
				description={errorText(invitationQuery.error)}
			>
				<Button
					variant="outline"
					onClick={() => void invitationQuery.refetch()}
				>
					{m.server_read_retry()}
				</Button>
			</Notice>
		);
	}

	const wayOut = (
		<Button variant="outline" asChild>
			{sessionMode === "signedIn" ? (
				<Link to="/team">{m.auth_invite_action_go_to_teams()}</Link>
			) : (
				<Link to="/login">{m.auth_invite_action_go_to_sign_in()}</Link>
			)}
		</Button>
	);

	if (!invitation) {
		return (
			<Notice
				icon={AlertCircle}
				tone="error"
				title={m.auth_invite_not_found_title()}
				description={m.auth_invite_not_found_description()}
			>
				{wayOut}
			</Notice>
		);
	}

	if (invitation.status === "expired") {
		return (
			<Notice
				icon={Clock}
				title={m.auth_invite_expired_title()}
				description={m.auth_invite_expired_description({
					invitedByName: invitation.invitedByName,
				})}
			>
				{wayOut}
			</Notice>
		);
	}

	if (invitation.status !== "pending") {
		return (
			<Notice
				icon={Check}
				title={m.auth_invite_used_title()}
				description={m.auth_invite_used_description({
					status: getInvitationStatusLabel(invitation.status, m),
				})}
			>
				{wayOut}
			</Notice>
		);
	}

	const currentEmail = otherAccountEmail(session, invitation.email);
	if (currentEmail !== null) {
		return (
			<Notice
				icon={Users}
				title={m.auth_invite_other_account_title()}
				description={m.auth_invite_other_account({
					invitedEmail: invitation.email,
					currentEmail,
				})}
			>
				<Button variant="outline" asChild>
					<Link to="/home">{m.auth_invite_action_go_to_dashboard()}</Link>
				</Button>
				<Button
					onClick={() => switchAccount.mutate(invitation.email)}
					disabled={switchAccount.isPending}
				>
					{m.auth_invite_action_switch_account()}
				</Button>
			</Notice>
		);
	}

	if (sessionMode !== "signedIn")
		return authForm(invitationAuthView(sessionMode, view));

	return (
		<Notice
			icon={Users}
			tone="primary"
			title={m.auth_invite_header_title()}
			description={
				<>
					<span className="font-medium text-foreground">
						{invitation.invitedByName}
					</span>{" "}
					{m.auth_invite_header_description_join()}{" "}
					<span className="font-medium text-foreground">
						{invitation.teamName}
					</span>{" "}
					{m.auth_invite_header_description_role_prefix()}{" "}
					<span className="font-medium text-foreground">
						{getInvitationRoleLabel(invitation.role, m)}
					</span>
					{m.auth_invite_header_description_role_suffix()}
				</>
			}
		>
			<Button
				variant="outline"
				className="h-10 flex-1"
				onClick={() => answer.decline(invitation.id)}
				disabled={answer.isPending}
			>
				<X size={16} className="mr-2" />
				{m.auth_invite_action_decline()}
			</Button>
			<Button
				className="h-10 flex-1"
				onClick={() => answer.accept(invitation.id)}
				disabled={answer.isPending}
			>
				{answer.isPending ? (
					<Loader2 size={16} className="mr-2 animate-spin" />
				) : (
					<Check size={16} className="mr-2" />
				)}
				{m.auth_invite_action_accept()}
			</Button>
		</Notice>
	);
}

const NOTICE_TONES = {
	neutral: "bg-muted text-muted-foreground",
	error: "bg-destructive/10 text-destructive",
	primary: "bg-primary/10 text-primary",
};

/** One state of the page. Its heading takes the focus, because it replaces what was there. */
function Notice({
	icon: Icon,
	tone = "neutral",
	title,
	description,
	children,
}: {
	icon: ComponentType<{ className?: string }>;
	tone?: keyof typeof NOTICE_TONES;
	title: string;
	description: ReactNode;
	children: ReactNode;
}) {
	const heading = useRef<HTMLHeadingElement>(null);
	// biome-ignore lint/correctness/useExhaustiveDependencies: A new title is a new state.
	useEffect(() => heading.current?.focus(), [title]);
	return (
		<div className="w-full text-center">
			<div
				className={cn(
					"mx-auto mb-4 flex size-12 items-center justify-center rounded-full",
					NOTICE_TONES[tone],
				)}
			>
				<Icon className="size-6" />
			</div>
			<h1
				ref={heading}
				tabIndex={-1}
				className="font-semibold text-2xl tracking-tight outline-none"
			>
				{title}
			</h1>
			<p className="wrap-anywhere mx-auto mt-2 max-w-80 text-muted-foreground text-sm">
				{description}
			</p>
			<div className="mt-6 flex flex-wrap justify-center gap-3">{children}</div>
		</div>
	);
}
