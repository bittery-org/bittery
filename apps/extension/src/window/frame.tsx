import { cn, Wordmark } from "@bittery/ui";
import type { ReactNode } from "react";

export function Asking({
	picture,
	title,
	host,
	text,
	children,
	isDoor = false,
}: {
	picture?: ReactNode;
	title: string;
	/** Who wants to know it. */
	host?: string;
	text?: ReactNode;
	children: ReactNode;
	isDoor?: boolean;
}) {
	return (
		<main
			className={cn(
				"asking flex flex-col px-7 pt-7 text-center [&_small]:text-ink-soft",
				isDoor ? "pb-3.5" : "pb-4",
			)}
		>
			{isDoor && (
				<Wordmark className="mx-auto h-5 w-auto shrink-0 text-brand" />
			)}
			<header className="grid justify-items-center [overflow-wrap:anywhere]">
				{picture && (
					<div className={isDoor ? "mt-9.25 mb-3.5" : "mb-4"}>{picture}</div>
				)}
				<h1
					className={cn(
						"font-semibold text-title leading-7 tracking-title",
						isDoor && !picture && "mt-13.25",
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
			<div className={cn("flex flex-1 flex-col", isDoor ? "pt-5.5" : "pt-5")}>
				{children}
			</div>
		</main>
	);
}
