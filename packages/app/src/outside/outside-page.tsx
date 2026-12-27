import { useI18n } from "@bittery/i18n/react";
import { cn, Spinner, StepMarks, Wordmark } from "@bittery/ui";
import { useHydrated } from "@tanstack/react-router";
import { type ReactNode, useContext, useEffect, useRef } from "react";
import { serverLabel } from "../local-server";
import { AccountServerContext } from "./account-server";

/** The same table as in the app, with one lamp over it where the person sits. */
export const outsideGround =
	"bg-page bg-no-repeat bg-[image:radial-gradient(38rem_20rem_at_50%_15rem,var(--color-lamp),transparent),radial-gradient(62rem_34rem_at_50%_0,var(--color-glow),transparent)]";

/**
 * Every page before the app: a headline, one question, one button, and no box around them. Where a key
 * is needed, the sheet of paper it stands on lies beside it.
 */
export function OutsidePage({
	beside,
	showsAllOfBeside = false,
	children,
}: {
	beside?: ReactNode;
	/** On the phone only the top of the sheet shows, unless somebody needs all of it. */
	showsAllOfBeside?: boolean;
	children: ReactNode;
}) {
	return (
		<main
			className={cn(
				outsideGround,
				"grid min-h-dvh grid-rows-[var(--frame-top)_1fr_auto]",
			)}
		>
			<header className="flex items-center justify-center text-brand">
				<Wordmark className="h-6 w-auto translate-y-[6%]" />
			</header>
			<div
				className={cn(
					"mx-auto pt-[clamp(2rem,11dvh,7.5rem)] pb-16 low:pt-[clamp(1rem,6dvh,3rem)] low:pb-8 phone:pt-6",
					beside
						? "grid w-[min(56rem,100%-5rem)] grid-cols-[19rem_minmax(0,25rem)] items-start justify-between gap-8 phone:block phone:w-[calc(100%-4.5rem)] phone:pt-0"
						: "w-[min(25rem,100%-2.5rem)] phone:w-[calc(100%-4.5rem)]",
				)}
			>
				{beside && (
					<div
						className={cn(
							"pt-2 phone:-mx-9 phone:grid phone:justify-items-center phone:pt-3",
							showsAllOfBeside
								? "phone:pb-8"
								: "phone:mb-5 phone:h-46 phone:has-[[data-asked=recoveryKey]]:h-52 phone:content-start phone:overflow-hidden phone:[mask-image:linear-gradient(#000_72%,transparent)]",
						)}
					>
						{beside}
					</div>
				)}
				<section className="min-w-0">{children}</section>
			</div>
			<OutsideFoot className="pb-6" />
		</main>
	);
}

/** Where the person is, and the other language. */
export function OutsideFoot({ className }: { className?: string }) {
	const server = useContext(AccountServerContext);
	return (
		<footer
			className={cn(
				"flex justify-center gap-4 text-ink-quiet text-tiny",
				className,
			)}
		>
			{server && <span>{serverLabel(server.url)}</span>}
			<OtherLanguage />
		</footer>
	);
}

/** There are two, so one word that names the other one is enough. */
export function OtherLanguage({
	isStored = true,
	className,
}: {
	/** Whoever only visits leaves nothing behind in this browser. */
	isStored?: boolean;
	className?: string;
}) {
	const { m, locale, setLocale } = useI18n();
	const other = locale === "de" ? "en" : "de";
	return (
		<button
			type="button"
			lang={other}
			onClick={() => setLocale(other, { isStored })}
			className={cn(quietLink, "text-[length:inherit]", className)}
		>
			{m.outside_other_language()}
		</button>
	);
}

/**
 * What the page is about. A page without a field has nothing to write into, so its headline takes the
 * focus, and a screen reader begins there.
 */
export function PageHead({
	title,
	step,
	hasFocus = false,
	children,
}: {
	title: string;
	/** Where somebody is on the way: the second of three. */
	step?: readonly [step: number, of: number];
	hasFocus?: boolean;
	children?: ReactNode;
}) {
	const { m } = useI18n();
	const heading = useRef<HTMLHeadingElement>(null);
	// biome-ignore lint/correctness/useExhaustiveDependencies: another title is another page
	useEffect(() => {
		if (hasFocus) heading.current?.focus({ preventScroll: true });
	}, [hasFocus, title]);
	return (
		<header className="mb-7">
			{step && (
				<div
					role="img"
					aria-label={m.outside_step({ step: step[0], of: step[1] })}
					className="mb-4.5"
				>
					<StepMarks done={step[0]} of={step[1]} />
				</div>
			)}
			<h1
				ref={heading}
				tabIndex={-1}
				className="mb-2.5 text-balance font-semibold text-hero leading-[1.2] tracking-hero outline-none [overflow-wrap:anywhere]"
			>
				{title}
			</h1>
			{children && (
				<p className="text-pretty text-ink-soft text-value leading-6 [overflow-wrap:anywhere] phone:text-row">
					{children}
				</p>
			)}
		</header>
	);
}

/** One question: its fields and the main button below them. */
export function OutsideForm({
	onSubmit,
	testId,
	children,
}: {
	onSubmit: () => void;
	testId?: string;
	children: ReactNode;
}) {
	return (
		<form
			// Without its script a browser would put the fields of a form into the address.
			method="post"
			noValidate
			data-testid={testId}
			onSubmit={(event) => {
				event.preventDefault();
				onSubmit();
			}}
			className="grid gap-3"
		>
			{children}
		</form>
	);
}

/** Something else that can be done here. On the phone it is higher than it looks. */
export const quietLink =
	"rounded-in font-quiet text-ink-quiet text-small transition-colors hover:text-ink hover:underline hover:underline-offset-[0.2em] disabled:pointer-events-none disabled:opacity-45 phone:relative phone:after:absolute phone:after:-inset-x-2 phone:after:-inset-y-3";

/** Below the main button: at most two ways to go on, one at each end. */
export function QuietLinks({
	children,
	className,
}: {
	children: ReactNode;
	className?: string;
}) {
	return (
		<div className={cn("mt-4 flex justify-between gap-4", className)}>
			{children}
		</div>
	);
}

export function SmallPrint({ children }: { children: ReactNode }) {
	return (
		<p className="mt-5 text-pretty text-ink-quiet text-small leading-5 [overflow-wrap:anywhere] phone:text-row phone:leading-6">
			{children}
		</p>
	);
}

/** The table while nobody knows yet what belongs on it. The ring only comes if it takes a while. */
export function WaitingPage() {
	const { m } = useI18n();
	const isHydrated = useHydrated();
	return (
		<main
			className={cn(
				outsideGround,
				"grid min-h-dvh grid-rows-[var(--frame-top)_1fr]",
			)}
		>
			<div className="flex items-center justify-center text-brand">
				<Wordmark className="h-6 w-auto translate-y-[6%]" />
			</div>
			<div
				role="status"
				className="grid animate-late content-start justify-self-center pt-[clamp(6rem,30dvh,18rem)] text-ink-quiet"
			>
				<Spinner className="size-5" />
				{/* The first page is rendered before anybody knows the language. */}
				<span className="sr-only">{isHydrated && m.outside_waiting()}</span>
			</div>
		</main>
	);
}
