import type { ReactNode } from "react";
import { cn } from "../lib/utils";

/*
 * Nothing here. The picture says what kind of nothing it is: dotted rows where the list will begin,
 * a single sign when all is well, a box with an edge when something is wrong.
 */

interface PlaceProps {
	title: string;
	children?: ReactNode;
	/** At most one main button. */
	actions?: ReactNode;
}

const ROWS = [
	[34, 58, 44],
	[52, 44, 60],
	[41, 62, 48],
] as const;

/** Writing that nobody can read yet. The width goes with it, a whole number of dots. */
export const dots =
	"h-1 bg-[radial-gradient(circle_at_0.125rem_50%,var(--color-ink)_0.1094rem,transparent_0.13rem)] bg-[length:0.5rem_0.25rem]";

const wholeDots = (percent: number) => `round(down, ${percent}%, 0.5rem)`;

/** Something belongs here. The first thing falls into the first row. */
export function EmptyPlace({
	title,
	children,
	actions,
	sign,
	mark,
	isWelcome = false,
	hasPeople = false,
}: PlaceProps & {
	/** In the first tile: a plus, if the main button makes the first one. */
	sign?: ReactNode;
	/** Behind each name: a star, the dot of a tag. */
	mark?: ReactNode;
	/** The very first look at Bittery. */
	isWelcome?: boolean;
	/** People belong here, so the tiles are round. */
	hasPeople?: boolean;
}) {
	return (
		<section
			className={cn(
				"grid justify-items-center text-center",
				!isWelcome && "phone:mt-2",
			)}
		>
			<ul
				aria-hidden
				className="pointer-events-none relative w-full overflow-hidden rounded-box bg-paper shadow-paper [mask-image:linear-gradient(#000_15%,transparent_97%)] dark:bg-linear-to-b dark:from-[oklch(1_0_0/0.045)] dark:to-[oklch(1_0_0/0.02)] dark:shadow-[inset_0_1px_0_oklch(1_0_0/0.09),inset_0_0_0_1px_oklch(1_0_0/0.05)]"
			>
				{ROWS.map(([name, second, third], row) => (
					<li
						key={name}
						className="relative grid h-row grid-cols-[var(--spacing-tile)_minmax(0,1fr)_minmax(0,1.12fr)_8.75rem] items-center gap-inset px-inset before:absolute before:top-0 before:right-0 before:left-[calc(2*var(--spacing-inset)+var(--spacing-tile))] before:h-px before:bg-line first:before:hidden phone:grid-cols-[var(--spacing-tile)_1fr] phone:gap-mid phone:before:left-[calc(var(--spacing-inset)+var(--spacing-tile)+var(--spacing-mid))]"
					>
						<span
							className={cn(
								"grid size-tile place-items-center",
								hasPeople ? "rounded-full" : "rounded-mark",
								sign && row === 0 ? "bg-brand/16 text-brand" : "bg-ink/7",
							)}
						>
							{row === 0 && sign}
						</span>
						<span className="flex min-w-0 items-center gap-2 text-ink-quiet [&_svg]:size-3.5 [&_svg]:fill-current">
							<i
								className={cn(dots, "opacity-34")}
								style={{ width: wholeDots(name) }}
							/>
							{mark}
						</span>
						<i
							className={cn(
								dots,
								"phone:hidden",
								sign && row === 0 ? "opacity-42" : "opacity-19",
							)}
							style={{ width: wholeDots(second) }}
						/>
						<i
							className={cn(
								dots,
								"phone:hidden",
								sign && row === 0 ? "opacity-42" : "opacity-19",
							)}
							style={{ width: wholeDots(third) }}
						/>
					</li>
				))}
			</ul>
			<Words
				title={title}
				actions={actions}
				isWelcome={isWelcome}
				className={isWelcome ? "-mt-3" : "-mt-2"}
			>
				{children}
			</Words>
		</section>
	);
}

/** Nothing to do, and that is good. Or nothing found, which is nobody's fault. */
export function QuietPlace({
	sign,
	isGood = false,
	isPageTitle = false,
	...words
}: Omit<PlaceProps, "title"> & {
	/** Below the title of a page one sentence is enough. */
	title?: string;
	sign: ReactNode;
	isGood?: boolean;
	/** Nothing else on the page has a title. */
	isPageTitle?: boolean;
}) {
	return (
		<section className="grid justify-items-center pt-[clamp(2.5rem,13dvh,7.5rem)] text-center">
			<span
				className={cn(
					"mb-4 grid size-13 place-items-center rounded-mark bg-quiet shadow-tile [&_svg]:size-6",
					isGood ? "text-good" : "text-ink-soft",
				)}
			>
				{sign}
			</span>
			<Words {...words} level={isPageTitle ? "h1" : "h2"} />
		</section>
	);
}

/** Something is wrong. Nothing else in Bittery looks like this. */
export function Problem({
	sign,
	title,
	children,
	actions,
	testId,
}: PlaceProps & { sign: ReactNode; testId?: string }) {
	return (
		<section
			role="alert"
			data-testid={testId}
			className="mt-3.5 phone:mt-2 grid grid-cols-[auto_minmax(0,1fr)] gap-4 rounded-box bg-danger-ink/6 p-5 shadow-[inset_0_0_0_1px_color-mix(in_oklab,var(--color-danger-ink)_32%,transparent)] phone:grid-cols-1"
		>
			<span className="grid size-11 place-items-center rounded-mark bg-danger-ink/14 text-danger-ink [&_svg]:size-5">
				{sign}
			</span>
			<div>
				<h2 className="font-semibold text-lead leading-6 tracking-lead">
					{title}
				</h2>
				<div className="mt-0.5 max-w-136 text-pretty text-ink-soft">
					{children}
				</div>
				{actions && (
					<div className="mt-4 flex flex-wrap gap-2 phone:*:flex-auto">
						{actions}
					</div>
				)}
			</div>
		</section>
	);
}

function Words({
	title,
	children,
	actions,
	isWelcome,
	level: Title = "h2",
	className,
}: Omit<PlaceProps, "title"> & {
	level?: "h1" | "h2";
	title?: string;
	isWelcome?: boolean;
	className?: string;
}) {
	return (
		<div
			className={cn(
				"grid max-w-116 justify-items-center px-4 phone:px-2",
				className,
			)}
		>
			{title && (
				<Title
					className={cn(
						isWelcome ? "text-hero tracking-hero" : "text-title tracking-title",
						"text-balance font-semibold leading-[1.3] [overflow-wrap:anywhere]",
					)}
				>
					{title}
				</Title>
			)}
			{children && (
				<div
					className={cn(
						"text-balance text-ink-soft",
						isWelcome ? "mt-2" : "mt-1.5",
					)}
				>
					{children}
				</div>
			)}
			{actions && (
				<div
					className={cn(
						"flex flex-wrap justify-center gap-2 phone:w-full phone:*:flex-auto",
						isWelcome ? "mt-7 phone:*:w-full" : "mt-5",
					)}
				>
					{actions}
				</div>
			)}
		</div>
	);
}
