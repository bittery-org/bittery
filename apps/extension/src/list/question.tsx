import { useI18n } from "@bittery/i18n/react";
import { Button, cn, Tile } from "@bittery/ui";
import { IconCheck } from "@bittery/ui/icons";
import { type ReactNode, useEffect, useRef } from "react";
import { RowWords, rowLine, rowLook } from "@/look/row";
import { FaceSign } from "@/look/vault";
import type { LoginToChange } from "@/runtime/save-messages";

/**
 * A question on a website. The page around it sees how high it is, so each has the same height, whatever it is about.
 * The buttons are always whole. In large text all of it scrolls, and else only what it is about.
 */
export function Question({
	title,
	host,
	testId,
	hasFailed,
	line,
	words,
	action,
	never,
	onNotNow,
	children,
}: {
	title: string;
	/** The website, where nothing below names it. */
	host?: string;
	testId: string;
	hasFailed: boolean;
	/** Above what there is to choose from. It stays in sight, however much that is. */
	line?: string;
	/** Below the one thing that it is about. */
	words?: string;
	/** The main button. Without `onClick` something has to be chosen first. */
	action: { word: string; onClick?: () => void };
	/** Not on this website any more. */
	never?: { word: string; onClick: () => void };
	onNotNow: () => void;
	children: ReactNode;
}) {
	const { m } = useI18n();
	const box = useRef<HTMLDivElement>(null);
	// In large text what went wrong would stand further down than anybody sees.
	useEffect(() => {
		if (hasFailed) box.current?.scrollTo(0, box.current.scrollHeight);
	}, [hasFailed]);
	return (
		// biome-ignore lint/a11y/noStaticElementInteractions: the key belongs to the buttons inside
		<div
			ref={box}
			data-testid={testId}
			className="-m-1.5 flex h-69 flex-col overflow-y-auto px-1.5 pt-4 pb-2"
			onKeyDown={({ key }) => {
				if (key === "Escape") onNotNow();
			}}
		>
			<header className="flex flex-wrap items-baseline justify-between gap-x-3 px-(--row-edge) pb-1">
				<h1 className="font-semibold text-lead leading-6 tracking-lead">
					{title}
				</h1>
				{host && (
					<span className="max-w-full truncate text-ink-soft text-small">
						{host}
					</span>
				)}
			</header>
			{line && (
				<p
					role="status"
					className="px-(--row-edge) pb-0.5 text-ink-soft text-small leading-4.5"
				>
					{line}
				</p>
			)}
			<div className="min-h-6 overflow-y-auto">{children}</div>
			{words && (
				<p className="text-pretty px-(--row-edge) pt-2 text-ink-soft text-small leading-4.5">
					{words}
				</p>
			)}
			<div className="mt-auto px-(--row-edge) pt-2">
				<Button
					variant="main"
					size="wide"
					disabled={action.onClick === undefined}
					onClick={action.onClick}
					className="h-auto min-h-wide whitespace-normal"
				>
					{action.word}
				</Button>
				<div
					className={cn(
						"mt-1 flex min-h-9 flex-wrap items-center justify-between gap-x-2 *:max-w-full *:[&[data-slot=button]]:-mx-3 *:[&[data-slot=button]]:h-auto *:[&[data-slot=button]]:min-h-9 *:[&[data-slot=button]]:whitespace-normal *:[&[data-slot=button]]:px-3 *:[&[data-slot=button]]:text-small",
						!hasFailed && !never && "justify-center",
					)}
				>
					{hasFailed ? (
						<p
							role="alert"
							className="min-w-0 flex-1 text-balance text-danger-ink text-small leading-4.25"
						>
							{m.save_failed()}
						</p>
					) : (
						never && (
							<Button variant="quiet" onClick={never.onClick}>
								{never.word}
							</Button>
						)
					)}
					<Button variant="quiet" onClick={onNotNow}>
						{m.save_not_now()}
					</Button>
				</div>
			</div>
		</div>
	);
}

/** Who signs in, on which website, and in which Vault that lies. */
export function About({
	host,
	userName,
	login,
}: {
	host: string;
	userName: string;
	login?: LoginToChange;
}) {
	const name = userName || login?.title;
	return (
		<div className={rowLine}>
			<Tile name={host.replace(/^www\./, "")} />
			<RowWords
				title={name || host}
				note={
					name &&
					// The one that is about to change has a name of its own. A long one never hides the website.
					[host, userName && login?.title].filter(Boolean).join(" · ")
				}
				place={
					login && (
						<span className="flex max-w-32 shrink-0 items-center gap-1.5 text-ink-soft text-small leading-5">
							<FaceSign vault={login.vault} className="size-3.75" />
							<span className="truncate">{login.vaultName}</span>
						</span>
					)
				}
			/>
		</div>
	);
}

/** Who else gets what is saved there, if anybody does. */
export function useOthers(login: LoginToChange | undefined): string {
	const { m } = useI18n();
	const count = login?.otherPeople ?? 0;
	if (count === 0) return "";
	return count === 1 ? m.save_change_person() : m.save_change_people({ count });
}

/** Which of them somebody means. Where the names are the same, the title says it. */
export function Logins({
	legend,
	logins,
	chosen,
	onChoose,
}: {
	legend: string;
	logins: readonly LoginToChange[];
	chosen: number | null;
	onChoose: (login: number) => void;
}) {
	const hasTitles = new Set(logins.map(({ title }) => title)).size > 1;
	return (
		<fieldset>
			<legend className="sr-only">{legend}</legend>
			{logins.map((login, at) => (
				<label
					key={at}
					data-row=""
					data-on={chosen === at || undefined}
					className={cn(
						rowLook,
						rowLine,
						"cursor-pointer has-focus-visible:shadow-ring",
					)}
				>
					<input
						type="radio"
						name="login"
						checked={chosen === at}
						onChange={() => onChoose(at)}
						className="absolute inset-0 cursor-pointer opacity-0"
					/>
					<FaceSign vault={login.vault} look="tile" />
					<RowWords
						title={login.userName || login.title}
						note={[
							hasTitles && login.userName && login.title,
							login.vaultName,
							login.account,
						]
							.filter(Boolean)
							.join(" · ")}
					/>
					{chosen === at && <IconCheck className="text-ink-soft" />}
				</label>
			))}
		</fieldset>
	);
}

/** One line that says something and goes by itself. */
export const Said = ({
	sign,
	action,
	testId,
	children,
}: {
	sign: ReactNode;
	action?: { word: string; onClick: () => void };
	testId?: string;
	children: ReactNode;
}) => (
	<div
		role="status"
		data-testid={testId}
		className="-m-1.5 flex min-h-12 flex-wrap items-center gap-x-2.5 py-1 pr-1.5 pl-4 font-medium"
	>
		{sign}
		<span className="min-w-0 flex-1 basis-24 py-1 [overflow-wrap:anywhere]">
			{children}
		</span>
		{action && (
			<Button
				variant="quiet"
				onClick={action.onClick}
				className="ml-auto px-3 text-small"
			>
				{action.word}
			</Button>
		)}
	</div>
);
