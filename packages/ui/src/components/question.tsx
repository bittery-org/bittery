import { AlertDialog } from "@base-ui/react/alert-dialog";
import { type ReactElement, type ReactNode, useRef } from "react";
import { cn } from "../lib/utils";
import { Button } from "./button";
import { layerMovement, veil } from "./dialog";

interface QuestionProps {
	open?: boolean;
	onOpenChange?: (open: boolean) => void;
	/** Opens it. Without one, `open` does. */
	trigger?: ReactElement;
	/** It is a question: "Remove Oskar?" */
	title: ReactNode;
	/** One sentence. For two or three consequences there is `QuestionPoints` as `children`. */
	description?: ReactNode;
	children?: ReactNode;
	/** Says what it does, never "OK". */
	confirmLabel: string;
	/** Without it there is only one answer, for what somebody has to have read. */
	cancelLabel?: string;
	onConfirm: () => void;
	/** Red, for what cannot be taken back. */
	isDangerous?: boolean;
	/** What is going on. The question cannot be left meanwhile. */
	busy?: string | false;
	isConfirmDisabled?: boolean;
	/** For work that can fail: the question stays until its owner closes it. */
	staysOpen?: boolean;
	testId?: string;
	cancelTestId?: string;
	confirmTestId?: string;
}

/** The end of a question: the safe answer first. On the phone both are as wide as the thumb needs. */
export const questionEnd =
	"mt-5 flex flex-wrap justify-end gap-2 phone:*:h-12 phone:*:flex-1 phone:*:text-row phone:*:last:flex-[1.6]";

/** Asks before something happens that nobody can take back. The safe answer has the focus. */
export function Question({
	open,
	onOpenChange,
	trigger,
	title,
	description,
	children,
	confirmLabel,
	cancelLabel,
	onConfirm,
	isDangerous,
	busy,
	isConfirmDisabled,
	staysOpen,
	testId,
	cancelTestId,
	confirmTestId,
}: QuestionProps) {
	const cancel = useRef<HTMLButtonElement>(null);
	const confirm = (
		<Button
			variant={isDangerous ? "danger" : "main"}
			busy={busy}
			disabled={isConfirmDisabled}
			onClick={onConfirm}
			data-testid={confirmTestId}
		>
			{confirmLabel}
		</Button>
	);
	return (
		<AlertDialog.Root
			open={open}
			onOpenChange={(next) => {
				if (!busy) onOpenChange?.(next);
			}}
		>
			{trigger && <AlertDialog.Trigger render={trigger} />}
			<QuestionLayer initialFocus={cancelLabel ? cancel : true} testId={testId}>
				<AlertDialog.Title className="text-balance font-semibold text-lead leading-5.5 tracking-lead">
					{title}
				</AlertDialog.Title>
				{description && (
					<AlertDialog.Description className="mt-1.5 text-pretty text-ink-soft">
						{description}
					</AlertDialog.Description>
				)}
				{children && <div className="mt-3.5">{children}</div>}
				<div className={questionEnd}>
					{cancelLabel && (
						<AlertDialog.Close
							ref={cancel}
							disabled={Boolean(busy)}
							data-testid={cancelTestId}
							render={<Button />}
						>
							{cancelLabel}
						</AlertDialog.Close>
					)}
					{staysOpen ? confirm : <AlertDialog.Close render={confirm} />}
				</div>
			</QuestionLayer>
		</AlertDialog.Root>
	);
}

/** Lower than a dialog. On the phone it comes from below. Shared with `Conversation`. */
export function QuestionLayer({
	initialFocus,
	testId,
	children,
}: {
	initialFocus: AlertDialog.Popup.Props["initialFocus"];
	testId?: string;
	children: ReactNode;
}) {
	return (
		<AlertDialog.Portal className="relative z-question">
			<AlertDialog.Backdrop forceRender className={veil} />
			<AlertDialog.Popup
				data-layer
				data-testid={testId}
				initialFocus={initialFocus}
				className={cn(
					layerMovement,
					"fixed inset-x-0 top-[clamp(4rem,22dvh,12rem)] mx-auto max-h-[calc(100dvh-5rem)] w-[min(26rem,100%-2rem)] overflow-y-auto rounded-box bg-lift bg-sheet p-5 shadow-raise outline-none phone:top-auto phone:bottom-2 phone:w-[calc(100%-1rem)] phone:pb-4",
				)}
			>
				{children}
			</AlertDialog.Popup>
		</AlertDialog.Portal>
	);
}

/** What will happen, one thing after the other. */
export function QuestionPoints({
	points,
}: {
	points: readonly { sign: ReactNode; title: string; text: string }[];
}) {
	return (
		<ul className="grid gap-3.5">
			{points.map(({ sign, title, text }) => (
				<li
					key={title}
					className="grid grid-cols-[1rem_1fr] gap-3 [&_svg]:mt-0.5 [&_svg]:text-ink-quiet"
				>
					{sign}
					<div>
						<b className="block font-medium">{title}</b>
						<span className="text-pretty text-ink-soft text-small">{text}</span>
					</div>
				</li>
			))}
		</ul>
	);
}
