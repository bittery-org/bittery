import { cn, dots } from "@bittery/ui";

/**
 * The list, asleep. These widths are invented and the same for everybody: neither how many Items
 * somebody has nor how long their names are may show on a locked screen.
 */
const WIDTHS = [
	[34, 58],
	[52, 44],
	[41, 62],
	[62, 50],
	[29, 66],
	[48, 40],
	[37, 58],
	[56, 48],
	[44, 64],
	[31, 52],
	[58, 42],
	[39, 60],
] as const;

/** They lie exactly where the list will be. */
export function SleepingRows() {
	return (
		<ul
			aria-hidden
			data-arrives
			className="pointer-events-none absolute inset-x-0 top-[clamp(27rem,58dvh,34rem)] bottom-0 mx-auto w-[min(44rem,100%)] overflow-hidden [mask-image:linear-gradient(transparent,#000_5rem,transparent_92%)] low:top-[clamp(24rem,66dvh,30rem)] columns:mx-0 columns:ml-[calc(max(var(--frame-gutter),(100%-var(--frame-left)-var(--frame-page)-var(--frame-right))/2)+var(--frame-left))] columns:w-[min(var(--frame-page),100%-2*var(--frame-gutter)-var(--frame-left)-var(--frame-right))] phone:top-[62dvh] phone:w-[calc(100%-2rem)]"
		>
			{WIDTHS.map(([name, second]) => (
				<li
					key={name}
					className="grid h-row grid-cols-[var(--spacing-tile)_minmax(0,1fr)_minmax(0,1.12fr)_8.75rem] items-center gap-inset px-inset phone:grid-cols-[var(--spacing-tile)_1fr] phone:gap-mid"
				>
					<i className="size-tile rounded-mark bg-ink opacity-6" />
					<i
						className={cn(dots, "opacity-30")}
						style={{ width: `round(down, ${name}%, 0.5rem)` }}
					/>
					<i
						className={cn(dots, "opacity-17 phone:hidden")}
						style={{ width: `round(down, ${second}%, 0.5rem)` }}
					/>
					<i
						className={cn(dots, "opacity-17 phone:hidden")}
						style={{ width: "round(down, 44%, 0.5rem)" }}
					/>
				</li>
			))}
		</ul>
	);
}
