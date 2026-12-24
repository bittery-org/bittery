import {
	errorText,
	isCancelled,
	type RuntimeListItem,
} from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, toast } from "@bittery/ui";
import { useState } from "react";

/** Two people changed this Item. Says so in its card, until somebody has said which version counts. */
export function VersionQuestion({ item }: { item: RuntimeListItem }) {
	const { m } = useI18n();
	return (
		<div
			role="alert"
			className="-mx-inset mb-3 flex flex-wrap items-center gap-3 rounded-in bg-quiet p-inset phone:mx-0 phone:mb-4 phone:px-4 phone:py-3.5"
			data-testid="version-question"
		>
			<p className="min-w-0 flex-1 basis-56 text-pretty">
				<b className="font-medium text-danger-ink">
					{item.changedBy.type === "member"
						? m.version_question({ name: item.changedBy.name })
						: m.version_question_device()}
				</b>{" "}
				{m.version_question_text()}
			</p>
			<VersionChoice item={item} />
		</div>
	);
}

export function VersionChoice({ item }: { item: RuntimeListItem }) {
	const { m } = useI18n();
	const client = useRuntimeClient();
	const [isBusy, setIsBusy] = useState(false);
	const { ownVersion, projection } = item;
	const choose = async (keep: "own" | "theirs") => {
		if (!ownVersion || !projection.editGuard) return;
		setIsBusy(true);
		try {
			const isChosen = await client.chooseVersion({
				accountId: item.accountId,
				operationId: ownVersion.operationId,
				keep,
				guard: projection.editGuard,
			});
			if (isChosen) toast.success(m.version_chosen());
			else toast.warning(m.version_changed_again());
		} catch (error) {
			if (!isCancelled(error)) toast.error(errorText(error));
		} finally {
			setIsBusy(false);
		}
	};
	return (
		<div className="flex shrink-0 flex-wrap gap-2">
			<Button disabled={isBusy} onClick={() => void choose("own")}>
				{m.version_keep_own()}
			</Button>
			<Button disabled={isBusy} onClick={() => void choose("theirs")}>
				{m.version_keep_theirs()}
			</Button>
		</div>
	);
}
