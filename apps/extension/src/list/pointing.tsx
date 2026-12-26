import { useI18n } from "@bittery/i18n/react";
import { IconAtSign, IconCheck, IconPasskey } from "@bittery/ui/icons";
import type { PointContent } from "@/runtime/list-messages";
import { Said } from "./question";

/** While somebody shows the fields: which one comes next, and at the end for which address it counts. */
export function Pointing({
	content: { step, host },
	onCancel,
}: {
	content: PointContent;
	onCancel: () => void;
}) {
	const { m } = useI18n();
	const cancel = { word: m.cancel(), onClick: onCancel };
	if (step === "done")
		return (
			<Said sign={<IconCheck className="text-good" />} testId="pointing">
				{m.point_done({ host })}
			</Said>
		);
	return (
		<Said
			sign={
				step === "password" ? (
					<IconPasskey className="text-ink-soft" />
				) : (
					<IconAtSign className="text-ink-soft" />
				)
			}
			action={cancel}
			testId="pointing"
		>
			<span className="font-normal text-small leading-4.5">
				{step === "password" ? m.point_password() : m.point_user_name()}
			</span>
		</Said>
	);
}
