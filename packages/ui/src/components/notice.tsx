import { useI18n } from "@bittery/i18n/react";
import type { ComponentProps, ReactNode } from "react";
import { IconX } from "../icons";
import { cn } from "../lib/utils";
import { IconButton } from "./icon-button";

/** For a notice that has to be on the page before it says something, so that a screen reader hears it. */
export const noticeLook =
	"steps-back mb-4 flex items-center gap-3.5 rounded-box bg-key py-3.5 pr-3.5 pl-4 text-ink shadow-key phone:flex-wrap [&>.lucide]:text-ink-soft";

/** Stands there only while there is something to do. At most one main button. */
export function Notice({
	sign,
	title,
	children,
	action,
	onHide,
	isTall = false,
	className,
	...props
}: Omit<ComponentProps<"div">, "title"> & {
	sign: ReactNode;
	title: ReactNode;
	action?: ReactNode;
	/** For what somebody may want out of sight. It stays where it belongs. */
	onHide?: () => void;
	/** It says more than two lines, so its sign and its button stand beside the first of them. */
	isTall?: boolean;
}) {
	const { m } = useI18n();
	return (
		<div
			data-moves
			className={cn(
				noticeLook,
				isTall && "items-start [&>.lucide]:mt-0.5",
				className,
			)}
			{...props}
		>
			{sign}
			<div className="min-w-0 flex-1 phone:basis-[calc(100%-2.5rem)]">
				<p className="font-medium">{title}</p>
				{children && (
					<div className="text-pretty text-ink-soft text-small">{children}</div>
				)}
			</div>
			<div className="flex shrink-0 gap-2 empty:hidden phone:flex-1 phone:[&>button]:h-11 phone:[&>button]:flex-1">
				{action}
			</div>
			{onHide && (
				<IconButton
					label={m.ui_hide_notice()}
					onClick={onHide}
					className="-ml-2"
				>
					<IconX />
				</IconButton>
			)}
		</div>
	);
}

/** One quiet line above a list, for what somebody only has to know. */
export function StatusLine({
	sign,
	children,
}: {
	sign: ReactNode;
	children: ReactNode;
}) {
	return (
		<p
			role="status"
			className="mt-1.5 mb-3 flex items-center gap-2 px-inset text-ink-soft text-small [&_b]:font-medium [&_b]:text-ink"
		>
			{sign}
			<span>{children}</span>
		</p>
	);
}
