import { useI18n } from "@bittery/i18n/react";
import { useSecondsUntil, useSecretUntil } from "@bittery/ui";

/** How long a secret stays on the clipboard: words below its name, and a line that runs empty. */
export function CopyClock({ place }: { place: string }) {
	const until = useSecretUntil(place);
	return until === null ? null : <Running key={until} until={until} />;
}

function Running({ until }: { until: number }) {
	const { m } = useI18n();
	const seconds = useSecondsUntil(until);
	return (
		<>
			<span className="animate-rise text-ink-soft text-tiny tabular-nums">
				{seconds > 0
					? m.item_copied_for({ seconds })
					: m.item_copied_until_back()}
			</span>
			<span
				aria-hidden
				data-keeps-moving
				className="absolute inset-x-inset bottom-0 h-0.5 origin-left animate-drain rounded-r-[2px] bg-brand phone:inset-x-4"
			/>
		</>
	);
}
