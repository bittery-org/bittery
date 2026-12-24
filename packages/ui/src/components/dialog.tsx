import { Dialog as BaseDialog } from "@base-ui/react/dialog";
import { useI18n } from "@bittery/i18n/react";
import type { ComponentProps } from "react";
import { IconChevronLeft, IconX } from "../icons";
import { cn } from "../lib/utils";

/** The veil, and the way a dialog and a question come and go. */
export const veil =
	"fixed inset-0 bg-veil transition-opacity duration-160 data-starting-style:opacity-0 data-ending-style:opacity-0 data-ending-style:duration-120";
export const layerMovement =
	"transition-[opacity,transform] duration-200 ease-move data-starting-style:-translate-y-2.5 data-starting-style:scale-[0.985] data-starting-style:opacity-0 data-ending-style:scale-[0.985] data-ending-style:opacity-0 data-ending-style:duration-120 data-ending-style:ease-in phone:data-starting-style:translate-y-10 phone:data-starting-style:scale-100 phone:data-ending-style:translate-y-8 phone:data-ending-style:scale-100";

/**
 * For what has no row yet: a new Item, a new Vault, an Invitation. Whatever has a row opens there.
 */
export const Dialog = BaseDialog.Root;
export const DialogTrigger = BaseDialog.Trigger;

/** It hangs at a fixed height, so it grows downwards and never jumps. On the phone it fills the screen. */
export function DialogContent({
	className,
	children,
	...props
}: BaseDialog.Popup.Props) {
	const { m } = useI18n();
	return (
		<BaseDialog.Portal className="relative z-dialog">
			{/* A dialog above another one darkens that one too. */}
			<BaseDialog.Backdrop forceRender className={veil} />
			<BaseDialog.Popup
				data-layer
				data-slot="dialog-content"
				className={cn(
					layerMovement,
					"fixed inset-x-0 top-21 mx-auto flex max-h-[calc(100dvh-7.25rem)] w-[min(33rem,100%-2rem)] flex-col gap-4 overflow-y-auto overscroll-contain rounded-box bg-lift bg-sheet px-6 pt-5 shadow-raise outline-none [--sheet-inset:1.5rem] [scrollbar-color:var(--color-line-strong)_transparent] [scrollbar-width:thin] low:top-8 low:max-h-[calc(100dvh-4rem)] phone:inset-0 phone:max-h-none phone:w-full phone:rounded-none phone:bg-none phone:px-5 phone:pt-0 phone:shadow-none phone:[--sheet-inset:1.25rem]",
					// The end of a form brings its own distance.
					"after:block after:h-1 after:shrink-0 has-[[data-slot=dialog-footer]]:after:hidden",
					className,
				)}
				{...props}
			>
				{children}
				<BaseDialog.Close
					aria-label={m.ui_close()}
					className="absolute top-4 right-4 grid size-tap place-items-center rounded-full text-ink-soft transition-colors hover:bg-quiet-strong hover:text-ink phone:top-2 phone:right-auto phone:left-2 phone:size-11 phone:text-ink"
				>
					<IconX className="phone:hidden" />
					<IconChevronLeft className="hidden size-5 phone:block" />
				</BaseDialog.Close>
			</BaseDialog.Popup>
		</BaseDialog.Portal>
	);
}

export function DialogHeader({ className, ...props }: ComponentProps<"div">) {
	return (
		<div
			className={cn(
				"flex shrink-0 flex-col gap-1 pr-8 phone:pr-0 phone:pl-8",
				className,
			)}
			{...props}
		/>
	);
}

export function DialogTitle({ className, ...props }: BaseDialog.Title.Props) {
	return (
		<BaseDialog.Title
			className={cn(
				"font-semibold text-lead leading-6 tracking-lead phone:flex phone:h-15 phone:items-center",
				className,
			)}
			{...props}
		/>
	);
}

export function DialogDescription({
	className,
	...props
}: BaseDialog.Description.Props) {
	return (
		<BaseDialog.Description
			className={cn("text-pretty text-ink-soft phone:-ml-8", className)}
			{...props}
		/>
	);
}

/**
 * The end of a form stays in sight, however long the form is. The main button comes last and stands
 * at the right, "Cancel" before it, and what is quiet comes first with `mr-auto`.
 */
export function DialogFooter({ className, ...props }: ComponentProps<"div">) {
	return (
		<div
			data-slot="dialog-footer"
			className={cn(
				"-mx-(--sheet-inset) sticky bottom-0 z-2 mt-auto flex shrink-0 flex-wrap items-center justify-end gap-2 bg-linear-to-b from-transparent to-[0.75rem] to-sheet-end px-(--sheet-inset) pt-3.5 pb-5 phone:pb-[calc(0.75rem+env(safe-area-inset-bottom))] phone:*:h-12 phone:*:flex-1 phone:*:text-row",
				className,
			)}
			{...props}
		/>
	);
}
