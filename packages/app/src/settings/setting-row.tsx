import { cn, DialogFooter, Paper, Row } from "@bittery/ui";
import {
	IconChevronDown,
	IconCircleAlert,
	IconCircleCheck,
} from "@bittery/ui/icons";
import type { ComponentProps, ReactNode } from "react";
import { type SettingId, useSettings } from "./settings-context";

/** Settings that belong together, on one paper. */
export function SettingGroup({
	id,
	heading,
	children,
}: {
	id: string;
	heading?: string;
	children: ReactNode;
}) {
	return (
		<section
			id={id}
			className="mt-7 scroll-mt-[calc(var(--below-frame)+0.75rem)]"
		>
			{heading && (
				<h2
					data-moves
					className="steps-back mb-1.5 flex h-6 items-center px-inset font-medium text-ink-quiet text-tiny"
				>
					{heading}
				</h2>
			)}
			<Paper aria-label={heading}>{children}</Paper>
		</section>
	);
}

/** One setting. The closed row says already what is set, and it opens where it stands. */
export function SettingRow({
	id,
	sign,
	name,
	state,
	isDangerous = false,
	children,
}: {
	id: SettingId;
	sign: ReactNode;
	name: string;
	state: ReactNode;
	isDangerous?: boolean;
	/** What the open card shows. It is only there while the card is open. */
	children: ReactNode;
}) {
	const { openId, open, close } = useSettings();
	const isOpen = openId === id;
	return (
		<Row
			id={id}
			look="tall"
			testId={`setting-${id}`}
			picture={
				<span
					aria-hidden
					className={cn(
						"grid size-tile place-items-center rounded-mark bg-key text-ink-soft shadow-key phone:mt-0.5 [&_svg]:size-[47%]",
						isDangerous && "text-danger-ink",
						isOpen && "phone:mt-0",
					)}
				>
					{sign}
				</span>
			}
			title={
				isDangerous && !isOpen ? (
					<span className="text-danger-ink">{name}</span>
				) : (
					name
				)
			}
			detail={state}
			actions={<IconChevronDown className="size-3.5" />}
			onOpen={() => open(id)}
			card={
				isOpen
					? { content: children, onClose: close, testId: "setting-card" }
					: null
			}
		/>
	);
}

/** What is fine says so, and what is worth doing says that too. */
export function SettingState({
	isGood,
	children,
}: {
	isGood: boolean;
	children: ReactNode;
}) {
	const Sign = isGood ? IconCircleCheck : IconCircleAlert;
	return (
		<span
			className={cn(
				"inline-flex min-w-0 max-w-full items-center gap-1.5 align-top phone:items-start",
				!isGood && "text-symbol",
			)}
		>
			<Sign
				className={cn(
					"size-3.5 shrink-0 phone:mt-[0.1875rem]",
					isGood && "text-good",
				)}
			/>
			<span className="truncate phone:whitespace-normal">{children}</span>
		</span>
	);
}

/** A setting with so few possibilities that all of them stand in its line. It counts at once. */
export function SettingLine({
	name,
	children,
}: {
	name: string;
	children: ReactNode;
}) {
	return (
		<li
			data-moves
			className="steps-back relative flex min-h-13 items-center justify-between gap-4 px-inset text-ink before:absolute before:inset-x-inset before:top-0 before:h-px before:bg-line first:before:hidden phone:flex-col phone:items-stretch phone:gap-2 phone:pt-3 phone:pb-3.5"
		>
			<span className="font-medium">{name}</span>
			{children}
		</li>
	);
}

/** The form in an open setting. Its words have the same column as in an open Item. */
export function SettingForm({
	onSubmit,
	className,
	children,
	...props
}: Omit<ComponentProps<"form">, "onSubmit"> & { onSubmit: () => void }) {
	return (
		<form
			// Without its script a browser would put the fields of a form into the address.
			method="post"
			noValidate
			onSubmit={(event) => {
				event.preventDefault();
				onSubmit();
			}}
			className={cn(settingStack, className)}
			{...props}
		>
			{children}
		</form>
	);
}

export const settingStack = "grid gap-2 [--form-label:12.25rem]";

/** One or two sentences in a card. What matters most in them is a `<b>`. */
export function SettingText({ className, ...props }: ComponentProps<"p">) {
	return (
		<p
			className={cn(
				"mb-1 max-w-xl text-pretty text-ink-soft [&_b]:font-strong [&_b]:text-ink",
				className,
			)}
			{...props}
		/>
	);
}

/** The buttons of a card. On the phone they stand right below what they belong to. */
export const SettingEnd = ({
	className,
	...props
}: ComponentProps<typeof DialogFooter>) => (
	<DialogFooter className={cn("phone:pt-4", className)} {...props} />
);
