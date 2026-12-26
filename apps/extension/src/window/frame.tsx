import { useI18n } from "@bittery/i18n/react";
import { cn, IconButton, StepMarks, Wordmark } from "@bittery/ui";
import { IconChevronLeft } from "@bittery/ui/icons";
import { type ReactNode, useEffect } from "react";

/**
 * A question that fills the window: a passkey, a server, and all that comes before somebody is in. A `Door` is
 * the same with the name of Bittery above it.
 */
export function Asking({
	picture,
	step,
	title,
	host,
	text,
	children,
	isDoor = false,
	className,
}: {
	picture?: ReactNode;
	step?: { at: number; label: string };
	title: string;
	/** Who wants to know it. */
	host?: string;
	text?: ReactNode;
	children: ReactNode;
	isDoor?: boolean;
	className?: string;
}) {
	return (
		<main
			className={cn(
				"asking flex flex-col px-7 pt-7 text-center [&_[data-tall]_button[aria-haspopup]]:text-value [&_[data-tall]_input:not(.font-mono)]:text-value [&_small]:text-ink-soft",
				// What somebody chooses from opens in here, and the browser makes the window as high as the page.
				isDoor ? "pb-3.5" : "pb-4 has-[[aria-expanded=true]]:min-h-115",
				className,
			)}
		>
			{isDoor && (
				<Wordmark className="mx-auto h-5 w-auto shrink-0 text-brand" />
			)}
			<header className="grid justify-items-center [overflow-wrap:anywhere]">
				{picture && (
					<div className={isDoor ? "mt-9.25 mb-3.5" : "mb-4"}>{picture}</div>
				)}
				{step && (
					<div role="img" aria-label={step.label} className="mt-9.25 mb-4">
						<StepMarks done={step.at} of={3} />
					</div>
				)}
				<h1
					className={cn(
						"font-semibold text-title leading-7 tracking-title",
						isDoor && !picture && !step && "mt-13.25",
					)}
				>
					{title}
				</h1>
				{host && <p className="mt-1 text-ink-soft text-value">{host}</p>}
				{text && (
					<div
						className={cn(
							"text-balance text-ink-soft",
							host ? "mt-2.5" : "mt-1",
						)}
					>
						{text}
					</div>
				)}
			</header>
			<div
				className={cn(
					"flex flex-1 flex-col",
					step ? "pt-4.5" : isDoor ? "pt-5.5" : "pt-5",
				)}
			>
				{children}
			</div>
		</main>
	);
}

export const Heading = ({ children }: { children: ReactNode }) => (
	<h2 className="relative truncate px-7 pt-4 pb-2 text-ink-soft text-small leading-4.5 first:pt-1">
		{children}
	</h2>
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
		<main className="ground flex min-h-145 flex-col [--color-sheet-end:var(--color-page)]">
			<header className="ground sticky top-0 z-3 flex items-center gap-1.5 p-3">
				<IconButton label={m.ui_back()} onClick={onBack}>
					<IconChevronLeft />
				</IconButton>
				<h1 className="font-semibold text-value">{title}</h1>
			</header>
			{children}
		</main>
	);
}

/** Stays at the lower edge of the window. What scrolls fades out above it. */
export const Foot = ({
	className,
	children,
}: {
	className?: string;
	children: ReactNode;
}) => (
	<footer
		className={cn(
			"sticky bottom-0 z-2 mt-auto flex items-center bg-page before:pointer-events-none before:absolute before:inset-x-0 before:bottom-full before:h-6 before:bg-linear-to-t before:from-page before:to-transparent",
			className,
		)}
	>
		{children}
	</footer>
);
