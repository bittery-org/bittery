import { useI18n } from "@bittery/i18n/react";
import { Avatar, cn, matches, TipLayer } from "@bittery/ui";
import { type ReactNode, useEffect, useLayoutEffect, useRef } from "react";
import { OtherLanguage, outsideGround } from "../outside/outside-page";

/**
 * What a stranger sees who opens a share link, often as their first contact with Bittery: one sheet of
 * white paper on the table, in the dark too. No account and no advertising.
 *
 * Nothing in this folder knows the Runtime, because whoever opens a link has no Account.
 */
export function SharedLinkPage({
	serverUrl,
	stage,
	isWide = false,
	back,
	children,
}: {
	serverUrl: string;
	/** Another one is another content of the same sheet. */
	stage: string;
	isWide?: boolean;
	/** For whoever sends a link and looks at its page inside the app: the way back. */
	back?: ReactNode;
	children: ReactNode;
}) {
	const { m } = useI18n();
	const sheet = useRef<HTMLElement>(null);
	useUnfold(sheet, stage);
	return (
		<main
			className={cn(
				outsideGround,
				"grid min-h-dvh grid-rows-[auto_1fr_auto] justify-items-center",
			)}
		>
			{/* On a Mac the three buttons of the window stand there first. */}
			<header className="flex h-14 w-full items-center justify-between pr-[max(1.25rem,(100%-62rem)/2)] pl-[max(1.25rem,(100%-62rem)/2,1.25rem+var(--window-buttons))] in-[.has-window-buttons]:h-(--frame-top) phone:h-12 phone:px-7">
				<span>{back}</span>
				<OtherLanguage isStored={false} className="text-small" />
			</header>
			<section
				ref={sheet}
				className={cn(
					"mb-10 self-start overflow-clip rounded-box shadow-leaf",
					isWide
						? "mt-[clamp(0.5rem,5dvh,3.5rem)] w-[min(34rem,100%-2rem)] phone:mt-0 phone:w-[calc(100%-3.5rem)]"
						: "mt-[clamp(0.5rem,9dvh,6rem)] low:mt-2 w-[min(26rem,100%-2rem)] phone:mt-1 phone:w-[calc(100%-4rem)]",
				)}
			>
				<div className="light bg-linear-to-b from-sheet to-paper text-ink">
					{children}
				</div>
			</section>
			<footer className="px-6 pb-6 text-balance text-center text-ink-quiet text-tiny leading-5">
				{m.share_page_about()}
				<br />
				{new URL(serverUrl).host}
			</footer>
			{!back && <TipLayer />}
		</main>
	);
}

/** The sheet unfolds to its next size, it does not jump. */
function useUnfold(sheet: { current: HTMLElement | null }, stage: string) {
	const before = useRef<{ stage: string; rect: DOMRect } | null>(null);
	useLayoutEffect(() => {
		const element = sheet.current;
		if (!element) return;
		const from = before.current;
		const to = element.getBoundingClientRect();
		before.current = { stage, rect: to };
		if (!from || from.stage === stage || matches("calm")) return;
		element.animate(
			[
				{
					width: `${from.rect.width}px`,
					height: `${from.rect.height}px`,
					transform: `translateY(${from.rect.top - to.top}px)`,
				},
				{
					width: `${to.width}px`,
					height: `${to.height}px`,
					transform: "none",
				},
			],
			{ duration: 360, easing: "cubic-bezier(0.22, 1, 0.36, 1)" },
		);
		for (const [at, child] of [
			...(element.firstElementChild?.firstElementChild?.children ?? []),
		].entries())
			child.animate([{ opacity: 0 }, { opacity: 1 }], {
				duration: 220,
				delay: 90 + Math.min(at, 8) * 40,
				fill: "backwards",
			});
	}, [sheet, stage]);
}

/** One thing in the middle of the sheet. Its headline takes the focus, because it replaces what was there. */
export function SheetMessage({
	sign,
	from,
	title,
	text,
	hasField = false,
	children,
}: {
	/** Stands there while nobody knows who sent the link. */
	sign: ReactNode;
	/** The name that the sender has chosen. Nobody has checked it, so the page never says so. */
	from?: string | null;
	title: string;
	text?: string;
	/** Then the field takes the focus. */
	hasField?: boolean;
	children?: ReactNode;
}) {
	const heading = useRef<HTMLHeadingElement>(null);
	// biome-ignore lint/correctness/useExhaustiveDependencies: another title is another message
	useEffect(() => {
		if (!hasField) heading.current?.focus({ preventScroll: true });
	}, [hasField, title]);
	return (
		<div className="grid justify-items-center px-7 pt-8 pb-7 text-center">
			<Avatar
				name={from ?? undefined}
				sign={from ? undefined : sign}
				className="mb-4 size-16 text-[1.25rem] [&_svg]:size-6"
			/>
			<h1
				ref={heading}
				tabIndex={-1}
				className="text-balance font-semibold text-title leading-[1.2] tracking-hero outline-none [overflow-wrap:anywhere]"
			>
				{title}
			</h1>
			{text && (
				<p className="mt-2.5 text-pretty text-ink-soft leading-6 [overflow-wrap:anywhere] mb-5">
					{text}
				</p>
			)}
			{children}
		</div>
	);
}

export function SheetSmallPrint({ children }: { children: ReactNode }) {
	return (
		<p className="mt-4 text-pretty text-ink-quiet text-small leading-5">
			{children}
		</p>
	);
}
