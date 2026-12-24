import { cn, IconButton, StepMarks, Wordmark } from "@bittery/ui";
import { IconChevronLeft } from "@bittery/ui/icons";
import { type ReactNode, useEffect } from "react";
import { useI18n } from "@/providers/i18n-provider";

/** Before somebody is in: the name of Bittery, one question, and its button at the bottom. */
export function Door({
	title,
	text,
	step,
	picture,
	children,
}: {
	title: string;
	text?: ReactNode;
	step?: { at: number; label: string };
	picture?: ReactNode;
	children: ReactNode;
}) {
	return (
		<main className="flex min-h-94 flex-col bg-[image:radial-gradient(22rem_14rem_at_50%_8rem,var(--color-lamp),transparent)] px-5 pt-5 pb-4">
			<Wordmark className="mx-auto h-5 w-auto text-brand" />
			<header className="mt-9 grid justify-items-center text-center">
				{picture}
				{step && (
					<div role="img" aria-label={step.label} className="mb-3.5">
						<StepMarks done={step.at} of={3} />
					</div>
				)}
				<h1 className="font-semibold text-title tracking-title [overflow-wrap:anywhere]">
					{title}
				</h1>
				{text && (
					<div className="mt-0.5 text-pretty text-ink-soft text-small [overflow-wrap:anywhere]">
						{text}
					</div>
				)}
			</header>
			<div className="mt-6 flex flex-1 flex-col">{children}</div>
		</main>
	);
}

export const Heading = ({ children }: { children: ReactNode }) => (
	<h2 className="truncate px-3 pt-3.5 pb-1.5 text-ink-soft text-small first:pt-1 [&_b]:font-medium [&_b]:text-ink">
		{children}
	</h2>
);

/** What holds rows. */
export const Sheet = ({ className, ...props }: React.ComponentProps<"ul">) => (
	<ul
		className={cn(
			"overflow-hidden rounded-box bg-paper shadow-paper",
			className,
		)}
		{...props}
	/>
);

/** What stands in place of the list, with a way back to it. */
export function Page({
	title,
	onBack,
	children,
}: {
	title: string;
	onBack: () => void;
	children: ReactNode;
}) {
	const { m } = useI18n();
	useEffect(() => {
		// Newer browsers return a Promise here, and React would take it for the way to clean up.
		window.scrollTo(0, 0);
	}, []);
	return (
		<main className="flex min-h-145 flex-col px-4 [--color-sheet-end:var(--color-page)] [--sheet-inset:1rem]">
			<header className="sticky top-0 z-3 -mx-4 flex items-center gap-1.5 bg-page px-3 pt-3 pb-2.5">
				<IconButton label={m.ui_back()} onClick={onBack}>
					<IconChevronLeft />
				</IconButton>
				<h1 className="font-semibold text-value">{title}</h1>
			</header>
			{children}
		</main>
	);
}
