import {
	useRuntimeCurrentUser,
	useRuntimeEntitlements,
} from "@bittery/client-runtime/react";
import { Button } from "@bittery/ui";
import { Link } from "@tanstack/react-router";
import { useI18n } from "@/providers/i18n-provider";

/** The plan has no Attachments. Whoever may change the plan also gets the way there. */
export function AttachmentsNotInPlan() {
	const { m } = useI18n();
	const entitlements = useRuntimeEntitlements();
	const user = useRuntimeCurrentUser();
	const role = user.status === "ready" ? user.data.role : undefined;
	const hasPlans =
		entitlements.status === "ready" && entitlements.data.billingEnabled;
	const canChangePlan = hasPlans && (role === "owner" || role === "admin");
	return (
		<div
			className="flex flex-wrap items-center justify-between gap-x-3 gap-y-2 rounded-md border bg-foreground/3 px-3 py-2.5"
			data-testid="attachments-not-in-plan"
		>
			<p className="min-w-0 flex-1 basis-48 text-muted-foreground text-sm">
				{role !== "member"
					? m.vaults_detail_items_attachments_not_in_plan()
					: m.vaults_detail_items_attachments_not_in_plan_ask()}
			</p>
			{canChangePlan && (
				<Button variant="outline" size="sm" asChild>
					<Link to="/billing">
						{m.vaults_detail_items_attachments_action_see_plans()}
					</Link>
				</Button>
			)}
		</div>
	);
}
