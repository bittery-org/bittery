import {
	useRuntimeClient,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import {
	Badge,
	Button,
	Card,
	CardContent,
	CardDescription,
	CardHeader,
	CardTitle,
} from "@bittery/ui";
import {
	IconCheck as Check,
	IconClock as Clock,
	IconMail as Mail,
	IconX as X,
} from "@bittery/ui/icons";
import { useQuery } from "@tanstack/react-query";
import { formatDistanceToNow } from "date-fns";
import { de as dateFnsDe, enUS as dateFnsEnUS } from "date-fns/locale";
import {
	MY_INVITATIONS_KEY,
	useAnswerInvitation,
} from "@/hooks/use-answer-invitation";
import { useI18n } from "@/providers/i18n-provider";

export function PendingInvitations() {
	const runtime = useRuntimeClient();
	const session = useRuntimeSession();
	const accountId = session.state === "unlocked" ? session.accountId : null;
	const answer = useAnswerInvitation();
	const pendingQuery = useQuery({
		queryKey: [...MY_INVITATIONS_KEY, accountId],
		queryFn: ({ signal }) => {
			if (!accountId) throw new Error("No unlocked Account");
			return runtime.listMyTeamInvitations({ accountId }, { signal });
		},
		enabled: !!accountId,
	});
	const { locale, m } = useI18n();

	if (pendingQuery.isLoading || !pendingQuery.data?.length) {
		return null;
	}
	const pendingCount = pendingQuery.data.length;
	const pendingDescription =
		pendingCount === 1
			? m.dashboard_pending_description_single({ count: pendingCount })
			: m.dashboard_pending_description_plural({ count: pendingCount });

	return (
		<Card className="overflow-hidden py-0">
			<CardHeader className="border-b py-5">
				<CardTitle className="flex items-center gap-2">
					<Mail className="size-4" />
					{m.dashboard_pending_title()}
				</CardTitle>
				<CardDescription>{pendingDescription}</CardDescription>
			</CardHeader>
			<CardContent className="space-y-3 p-4">
				<div className="space-y-3">
					{pendingQuery.data.map((invitation) => (
						<div
							key={invitation.id}
							className="flex flex-col gap-3 rounded-md border bg-foreground/3 p-3 sm:flex-row sm:items-center sm:justify-between"
						>
							<div className="space-y-1">
								<div className="flex flex-wrap items-center gap-2">
									<span className="font-medium">{invitation.teamName}</span>
									<Badge variant="secondary">{invitation.role}</Badge>
								</div>
								<div className="flex flex-wrap items-center gap-3 text-muted-foreground text-sm">
									<span>
										{m.dashboard_pending_invited_by({
											invitedBy: invitation.invitedBy,
										})}
									</span>
									<span className="flex items-center gap-1">
										<Clock className="h-3 w-3" />
										{m.dashboard_pending_expires({
											time: formatDistanceToNow(
												new Date(invitation.expiresAt),
												{
													addSuffix: true,
													locale: locale === "de" ? dateFnsDe : dateFnsEnUS,
												},
											),
										})}
									</span>
								</div>
							</div>
							<div className="flex gap-2">
								<Button
									size="sm"
									variant="outline"
									onClick={() => answer.decline(invitation.id)}
									disabled={answer.isPending}
									aria-label={m.auth_invite_action_decline()}
									data-testid="invitation-decline-button"
								>
									<X className="h-4 w-4" />
								</Button>
								<Button
									size="sm"
									onClick={() => answer.accept(invitation.id)}
									disabled={answer.isPending}
								>
									<Check className="mr-1 h-4 w-4" />
									{m.dashboard_pending_action_accept()}
								</Button>
							</div>
						</div>
					))}
				</div>
			</CardContent>
		</Card>
	);
}
