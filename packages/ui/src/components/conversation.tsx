import { AlertDialog } from "@base-ui/react/alert-dialog";
import { type KeyboardEvent, type ReactNode, useEffect, useRef } from "react";
import { IconCheck, IconMessage, IconX } from "../icons";
import { cn } from "../lib/utils";
import { Avatar } from "./avatar";
import { Button } from "./button";
import { QuestionLayer, questionEnd } from "./question";
import { StepMarks } from "./step-marks";

/** A second tap this soon belongs to the question before. */
const TOO_SOON_MS = 220;

interface ConversationProps {
	open: boolean;
	onOpenChange: (open: boolean) => void;
	/** The two who are talking to each other. */
	people: readonly [string, string];
	/** Open, or how it ended. */
	state?: "open" | "fits" | "wrong";
	/** What the two are talking about, while it is open. */
	sign?: ReactNode;
	/** How many steps there are, and how many are done. */
	progress?: { done: number; of: number };
	title: string;
	/** Below the title: a sentence, `QuestionPoints`, or a field. */
	children?: ReactNode;
	/** None is violet and none has the focus, so Enter leads nowhere. */
	answers?: readonly { value: string; label: string; isNone?: boolean }[];
	onAnswer?: (value: string) => void;
	/** The end of a step without answers: "Later", and the button that leads on. */
	end?: ReactNode;
	testId?: string;
}

/** A question during which two people speak to each other. Whoever hurries must not pass by accident. */
export function Conversation({
	open,
	onOpenChange,
	people,
	state = "open",
	sign,
	progress,
	title,
	children,
	answers = [],
	onAnswer,
	end,
	testId,
}: ConversationProps) {
	const heading = useRef<HTMLHeadingElement>(null);
	const list = useRef<HTMLDivElement>(null);
	const answeredAt = useRef(0);

	const answer = (value: string) => {
		const now = performance.now();
		if (now - answeredAt.current < TOO_SOON_MS) return;
		answeredAt.current = now;
		heading.current?.focus();
		onAnswer?.(value);
	};
	const onKeyDown = (event: KeyboardEvent) => {
		if (answers.length === 0) return;
		const number = Number(event.key);
		const byNumber = answers[number - 1];
		if (byNumber && !event.metaKey && !event.ctrlKey) {
			event.preventDefault();
			return answer(byNumber.value);
		}
		if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
		event.preventDefault();
		const buttons = [...(list.current?.querySelectorAll("button") ?? [])];
		const at = buttons.indexOf(document.activeElement as HTMLButtonElement);
		const step = event.key === "ArrowDown" ? 1 : -1;
		const next = at < 0 && step < 0 ? buttons.length - 1 : at + step;
		buttons[(next + buttons.length) % buttons.length]?.focus();
	};

	// The next step begins at its title, like the first one, or where somebody has to write.
	// biome-ignore lint/correctness/useExhaustiveDependencies: the title says that another step begins
	useEffect(() => {
		const field =
			heading.current?.parentElement?.querySelector<HTMLElement>(
				"[data-first-focus]",
			);
		(field ?? heading.current)?.focus({ preventScroll: true });
	}, [title]);

	return (
		<AlertDialog.Root open={open} onOpenChange={onOpenChange}>
			<QuestionLayer initialFocus={heading} testId={testId}>
				{/* biome-ignore lint/a11y/noStaticElementInteractions: the keys choose an answer below */}
				<div onKeyDown={onKeyDown}>
					<Between people={people} state={state} sign={sign} />
					{progress && <Progress {...progress} />}
					<AlertDialog.Title
						ref={heading}
						tabIndex={-1}
						className="font-semibold text-big leading-6.5 tracking-title outline-none"
					>
						{title}
					</AlertDialog.Title>
					<div className="mt-1.5 text-pretty text-ink-soft">{children}</div>
					<div ref={list} className="mt-4.5 grid gap-2 empty:hidden">
						{answers.map(({ value, label, isNone }) => (
							<Button
								key={value}
								size="wide"
								onClick={() => answer(value)}
								className={cn(
									"text-lead phone:text-lead",
									isNone && "bg-quiet shadow-none hover:bg-quiet-strong",
								)}
							>
								{label}
							</Button>
						))}
					</div>
					{end && <div className={questionEnd}>{end}</div>}
				</div>
			</QuestionLayer>
		</AlertDialog.Root>
	);
}

const between = {
	open: {
		sign: <IconMessage />,
		look: "text-ink-soft",
		line: "border-line-strong border-dotted",
	},
	fits: { sign: <IconCheck />, look: "text-good", line: "border-good" },
	wrong: {
		sign: <IconX />,
		look: "bg-danger-ink/12 text-danger-ink",
		line: "border-line-strong border-dotted",
	},
};

function Between({
	people,
	state,
	sign: openSign,
}: Pick<ConversationProps, "people" | "sign"> & {
	state: keyof typeof between;
}) {
	const { sign, look, line } = between[state];
	const dots = <i className={cn("mx-1 w-5 border-t-2", line)} />;
	return (
		<div aria-hidden className="mb-4.5 flex items-center">
			<Avatar name={people[0]} className="size-11 text-row" />
			{dots}
			<span
				className={cn(
					"grid size-9 place-items-center rounded-full bg-quiet [&_svg]:size-4.5",
					look,
				)}
			>
				{(state === "open" && openSign) || sign}
			</span>
			{dots}
			<Avatar name={people[1]} className="size-11 text-row" />
		</div>
	);
}

function Progress({ done, of }: { done: number; of: number }) {
	return (
		<div
			role="progressbar"
			aria-valuenow={done}
			aria-valuemin={0}
			aria-valuemax={of}
			className="mb-3.5"
		>
			<StepMarks done={done} of={of} isWide />
		</div>
	);
}
