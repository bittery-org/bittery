import { useI18n } from "@bittery/i18n/react";
import { cn } from "@bittery/ui";
import { useSecondsLeft } from "./one-time-code";

const LENGTH = 2 * Math.PI * 8;
/** From here on the colour says that the code will not last until it is typed. */
const LATE = 5;

/** How long a one-time code is still good. */
export function CodeRing({
	period = 30,
	className,
}: {
	period?: number;
	className?: string;
}) {
	const { m } = useI18n();
	const seconds = useSecondsLeft(period);
	const isLate = seconds <= LATE;
	return (
		<span
			className={cn(
				"inline-flex items-center gap-1.5 font-normal text-ink-quiet text-small tabular-nums transition-colors duration-slow",
				isLate && "text-symbol",
				className,
			)}
		>
			<svg
				viewBox="0 0 22 22"
				aria-hidden
				className="size-3.5 -rotate-90 fill-none stroke-3"
			>
				<circle cx="11" cy="11" r="8" className="stroke-line-strong" />
				<circle
					cx="11"
					cy="11"
					r="8"
					className="stroke-current transition-[stroke-dashoffset] duration-1000 ease-linear"
					strokeDasharray={LENGTH}
					strokeDashoffset={LENGTH * (1 - seconds / period)}
				/>
			</svg>
			{isLate ? m.item_code_new_in({ seconds }) : m.item_code_left({ seconds })}
		</span>
	);
}
