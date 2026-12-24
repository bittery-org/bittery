import { Paper } from "./paper";

const WIDTHS = [34, 52, 28, 42, 58, 32, 46, 38, 50, 30, 44, 36];
const bar = "h-1.75 rounded-full bg-quiet-strong";

/** Twelve grey rows exactly where the real ones will be. They only start to pulse if it takes a while. */
export function LoadingRows({ label }: { label: string }) {
	return (
		<div role="status">
			<span className="sr-only">{label}</span>
			<Paper aria-hidden className="animate-pulse-late">
				{WIDTHS.map((width) => (
					<li
						key={width}
						className="relative grid h-row grid-cols-[var(--spacing-tile)_minmax(0,1fr)_minmax(0,0.95fr)_minmax(6.5rem,0.8fr)] items-center gap-mid px-inset pr-19 before:absolute before:top-0 before:right-inset before:left-[calc(var(--spacing-inset)+var(--spacing-tile)+var(--spacing-mid))] before:h-px before:bg-line first:before:hidden phone:grid-cols-[var(--spacing-tile)_minmax(0,1fr)] phone:pr-inset"
					>
						<span className="size-tile rounded-mark bg-quiet" />
						<i className={bar} style={{ width: `${width}%` }} />
						<i
							className={`${bar} phone:hidden`}
							style={{ width: `${70 - width / 2}%` }}
						/>
						<i className={`${bar} w-[46%] phone:hidden`} />
					</li>
				))}
			</Paper>
		</div>
	);
}
