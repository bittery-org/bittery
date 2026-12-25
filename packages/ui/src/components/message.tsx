import { useTheme } from "next-themes";
import type { CSSProperties, ReactNode } from "react";
import { Toaster as Sonner, toast as sonner } from "sonner";
import { IconCircleAlert, IconTriangleAlert } from "../icons";
import { Spinner } from "./spinner";

interface MessageOptions {
	id?: string | number;
	description?: ReactNode;
	/** "Undo", and only where it really goes back. */
	action?: { label: string; onClick: () => void };
	duration?: number;
	/** It is not there any more, whoever has closed it. */
	onGone?: () => void;
}

const SHOWN_MS = 3600;
const SHOWN_WITH_ACTION_MS = 8000;

const signs = {
	plain: null,
	error: <IconCircleAlert className="text-danger-ink" />,
	warning: <IconTriangleAlert className="text-symbol" />,
	loading: <Spinner />,
};

function show(
	kind: keyof typeof signs,
	text: ReactNode,
	{ id, description, action, duration, onGone }: MessageOptions = {},
): string | number {
	return sonner.custom(
		(shown) => (
			<div className="pointer-events-auto mx-auto flex min-h-10 w-fit items-center gap-3 rounded-[1.25rem] bg-lift bg-sheet px-3.5 py-2 font-medium text-ink text-small shadow-raise has-[button]:py-1 has-[button]:pr-1.5">
				{signs[kind]}
				<p className="min-w-0 text-pretty">
					{text}
					{description != null && (
						<span className="font-normal text-ink-soft"> {description}</span>
					)}
				</p>
				{action && (
					<button
						type="button"
						onClick={() => {
							action.onClick();
							sonner.dismiss(shown);
						}}
						className="h-7.5 shrink-0 rounded-full bg-quiet-strong px-3 font-strong"
					>
						{action.label}
					</button>
				)}
			</div>
		),
		{
			// An explicit `undefined` would replace the id that sonner makes.
			...(id != null && { id }),
			onDismiss: onGone,
			onAutoClose: onGone,
			duration:
				duration ??
				(kind === "loading"
					? Number.POSITIVE_INFINITY
					: action
						? SHOWN_WITH_ACTION_MS
						: SHOWN_MS),
		},
	);
}

/** One sentence that comes and goes by itself. Never for something a person has to decide. */
export const toast = Object.assign(
	(text: ReactNode, options?: MessageOptions) => show("plain", text, options),
	{
		success: (text: ReactNode, options?: MessageOptions) =>
			show("plain", text, options),
		info: (text: ReactNode, options?: MessageOptions) =>
			show("plain", text, options),
		error: (text: ReactNode, options?: MessageOptions) =>
			show("error", text, { duration: 8000, ...options }),
		warning: (text: ReactNode, options?: MessageOptions) =>
			show("warning", text, { duration: 8000, ...options }),
		loading: (text: ReactNode, options?: MessageOptions) =>
			show("loading", text, options),
		dismiss: (id?: string | number) => sonner.dismiss(id),
	},
);

/** Stands once in every app. There is only ever one message, above the bar of the phone. */
export function Toaster() {
	const { resolvedTheme } = useTheme();
	return (
		<Sonner
			theme={resolvedTheme === "light" ? "light" : "dark"}
			position="bottom-center"
			visibleToasts={1}
			offset={24}
			mobileOffset={{ bottom: "calc(5.5rem + env(safe-area-inset-bottom))" }}
			className="!z-message"
			// The place is as wide as the longest sentence may be. Only the message itself takes clicks.
			style={{ "--width": "min(40rem, 100vw - 2rem)" } as CSSProperties}
			toastOptions={{ className: "pointer-events-none w-full" }}
		/>
	);
}
