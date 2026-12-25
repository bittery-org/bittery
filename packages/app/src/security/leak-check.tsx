import { errorText, isCancelled } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, cn, Paper } from "@bittery/ui";
import { IconShield } from "@bittery/ui/icons";
import { useState } from "react";
import { useToast } from "../frame/messages";
import { useItems } from "../items/items-provider";
import { longDate } from "../items/time-word";

/** How far the check is. What nobody has answered yet is never called safe. */
export function useLeakCheck() {
	const toast = useToast();
	const runtime = useRuntimeClient();
	const { accountId, items, leakCheck } = useItems();
	const [isBusy, setIsBusy] = useState(false);
	const unchecked = items.filter(({ leak }) => leak === "unchecked").length;
	const turn = async (isOn: boolean) => {
		if (!accountId) return;
		setIsBusy(true);
		try {
			await runtime.setLeakCheck(accountId, isOn);
		} catch (error) {
			if (!isCancelled(error)) toast.error(errorText(error));
		} finally {
			setIsBusy(false);
		}
	};
	return {
		...leakCheck,
		unchecked,
		/** Every password has an answer. Only then the page may say that none is in a leak. */
		isComplete: leakCheck.isOn && leakCheck.checkedAt !== null && !unchecked,
		isBusy,
		turn,
	};
}

/** Asks before anything leaves this Device, and says what the service learns. */
export function LeakQuestion() {
	const { m } = useI18n();
	const { isOn, isBusy, turn } = useLeakCheck();
	if (isOn) return null;
	return (
		<Paper aria-label={m.leaks_title()} className="mb-4">
			<li
				data-testid="leak-check"
				className="relative flex min-h-15 items-center gap-3 py-2.5 pr-2.5 pl-inset phone:flex-wrap phone:items-start phone:px-4 phone:py-3.5"
			>
				<span
					aria-hidden
					className="grid size-tile shrink-0 place-items-center rounded-mark bg-key text-ink-soft shadow-key [&_svg]:size-[47%]"
				>
					<IconShield />
				</span>
				<div className="min-w-0 flex-1 phone:basis-[70%]">
					<h2 className="font-medium">{m.leaks_off()}</h2>
					<p className="text-pretty text-ink-quiet text-small">
						{m.leaks_what_leaves()}
					</p>
				</div>
				<Button
					busy={isBusy && m.leaks_turning_on()}
					onClick={() => void turn(true)}
					className="phone:h-11 phone:w-full"
				>
					{m.leaks_turn_on()}
				</Button>
			</li>
		</Paper>
	);
}

/** Below the passwords: when they were checked, how many were not, and the way to end it. */
export function LeakState({ isCentered = false }: { isCentered?: boolean }) {
	const { m } = useI18n();
	const { isOn, checkedAt, unchecked, isBusy, turn } = useLeakCheck();
	if (!isOn) return null;
	return (
		<p
			data-moves
			data-testid="leak-check"
			className={cn(
				"steps-back text-pretty px-inset pt-5 text-ink-quiet text-small",
				isCentered && "mx-auto mt-6 max-w-120 text-balance pt-0 text-center",
			)}
		>
			{checkedAt
				? m.leaks_checked({ date: longDate(checkedAt) })
				: m.leaks_not_yet()}{" "}
			{unchecked > 0 && (
				<b className="font-medium text-ink">
					{unchecked === 1
						? m.leaks_open_one()
						: m.leaks_open({ count: unchecked })}{" "}
				</b>
			)}
			{m.leaks_what_leaves()}{" "}
			<Button
				variant="quietLink"
				disabled={isBusy}
				onClick={() => void turn(false)}
				className="text-small"
			>
				{m.leaks_turn_off()}
			</Button>
		</p>
	);
}
