import { Button } from "@bittery/ui";
import { IconAtSign, IconCheck, IconKey } from "@bittery/ui/icons";
import { useI18n } from "@/providers/i18n-provider";
import type { PointContent } from "@/runtime/list-messages";

/** While somebody shows the fields: which one comes next, and at the end for which address it counts. */
export function Pointing({
	content: { step, host },
	onCancel,
}: {
	content: PointContent;
	onCancel: () => void;
}) {
	const { m } = useI18n();
	return (
		<div
			role="status"
			data-testid="pointing"
			className="flex min-h-8 items-center gap-2.5 px-3 text-pretty text-small"
		>
			{step === "done" ? (
				<IconCheck className="shrink-0 text-good" />
			) : step === "password" ? (
				<IconKey className="shrink-0 text-ink-soft" />
			) : (
				<IconAtSign className="shrink-0 text-ink-soft" />
			)}
			<span className="min-w-0 flex-1 py-1.5 leading-4.5 [overflow-wrap:anywhere]">
				{step === "done"
					? m.point_done({ host })
					: step === "password"
						? m.point_password()
						: m.point_user_name()}
			</span>
			{step !== "done" && (
				<Button variant="quiet" onClick={onCancel} className="-mr-3">
					{m.cancel()}
				</Button>
			)}
		</div>
	);
}
