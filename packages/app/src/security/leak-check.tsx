import { errorText, isCancelled } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { formatDate } from "@bittery/i18n/format/browser";
import { useI18n } from "@bittery/i18n/react";
import { Button, toast } from "@bittery/ui";
import { useState } from "react";
import { useItems } from "../items/items-provider";

/**
 * Asks before anything leaves this device, and says afterwards how much is known. What nobody has
 * answered yet is never called safe.
 */
export function LeakCheck() {
	const { m } = useI18n();
	const client = useRuntimeClient();
	const { accountId, items, leakCheck } = useItems();
	const [isBusy, setIsBusy] = useState(false);
	const unchecked = items.filter(({ leak }) => leak === "unchecked").length;
	const turn = async (isOn: boolean) => {
		if (!accountId) return;
		setIsBusy(true);
		try {
			await client.setLeakCheck(accountId, isOn);
		} catch (error) {
			if (!isCancelled(error)) toast.error(errorText(error));
		} finally {
			setIsBusy(false);
		}
	};
	return (
		<section
			aria-label={m.leaks_title()}
			data-testid="leak-check"
			className="flex flex-wrap items-center gap-x-4 gap-y-2 px-inset pt-5 text-small"
		>
			<div className="min-w-0 flex-1 basis-56 text-pretty text-ink-quiet">
				<p className="text-ink-soft">
					{!leakCheck.isOn
						? m.leaks_off()
						: leakCheck.checkedAt
							? m.leaks_checked({
									date: formatDate(new Date(leakCheck.checkedAt), {
										dateStyle: "long",
									}),
								})
							: m.leaks_not_yet()}
					{leakCheck.isOn &&
						unchecked > 0 &&
						` ${unchecked === 1 ? m.leaks_open_one() : m.leaks_open({ count: unchecked })}`}
				</p>
				<p>{m.leaks_what_leaves()}</p>
			</div>
			<Button
				variant={leakCheck.isOn ? "quiet" : "normal"}
				disabled={isBusy}
				onClick={() => void turn(!leakCheck.isOn)}
			>
				{leakCheck.isOn ? m.leaks_turn_off() : m.leaks_turn_on()}
			</Button>
		</section>
	);
}
