import { Field as BaseField } from "@base-ui/react/field";
import { OTPField } from "@base-ui/react/otp-field";
import type { ReactNode } from "react";
import { IconCircleAlert } from "../icons";
import { cn } from "../lib/utils";
import { fieldLook, Input } from "./input";

interface FieldProps {
	label: ReactNode;
	/** What helps while filling it in. Nothing if the field explains itself. */
	hint?: ReactNode;
	/** Stands in place of the hint. Whoever validates takes it away as soon as somebody writes. */
	error?: ReactNode;
	/** `Input`, `SecretInput`, `Textarea`, `PickerField`, or several of them in one line. */
	children: ReactNode;
	/** For what has no room for its word inside, like tags or several lines: the word stands above it. */
	wordAbove?: boolean;
	/** For a page with one question: high, and the word stands inside at every width. */
	isTall?: boolean;
	className?: string;
}

/**
 * One line of a form: what it is called, the field, and below what there is to say. The words have
 * the same column as in an open Item. On the phone the word stands inside the field.
 */
export function Field({
	label,
	hint,
	error,
	children,
	wordAbove = false,
	isTall = false,
	className,
}: FieldProps) {
	return (
		<BaseField.Root
			invalid={Boolean(error)}
			data-word-inside={wordAbove ? undefined : ""}
			data-tall={isTall ? "" : undefined}
			className={cn(
				"group/field relative grid grid-cols-[var(--form-label,8.5rem)_minmax(0,1fr)] items-center phone:grid-cols-1",
				wordAbove && "items-start phone:gap-1.5",
				isTall && "grid-cols-1",
				className,
			)}
		>
			<BaseField.Label
				className={cn(
					"text-ink-quiet text-small leading-5",
					wordAbove
						? "pt-2 phone:pt-0"
						: "phone:pointer-events-none phone:absolute phone:top-2 phone:left-4 phone:z-1 phone:text-tiny phone:leading-4",
					isTall &&
						"pointer-events-none absolute top-2 left-4 z-1 text-tiny leading-4",
				)}
			>
				{label}
			</BaseField.Label>
			<div className="flex min-w-0 items-center gap-1.5">{children}</div>
			{hint && !error && (
				<BaseField.Description className="col-start-2 pt-1 text-pretty text-ink-quiet text-tiny leading-4.5 group-data-tall/field:col-start-1 group-data-tall/field:px-0 group-data-tall/field:pt-1.5 phone:col-start-1 phone:px-4">
					{hint}
				</BaseField.Description>
			)}
			{error && (
				<BaseField.Error
					match
					role="alert"
					className="col-start-2 flex animate-rise gap-1.5 pt-1 text-danger-ink text-tiny leading-4.5 group-data-tall/field:col-start-1 group-data-tall/field:px-0 group-data-tall/field:pt-1.5 phone:col-start-1 phone:px-4 [&_svg]:mt-0.5 [&_svg]:size-3.5"
				>
					<IconCircleAlert />
					{error}
				</BaseField.Error>
			)}
		</BaseField.Root>
	);
}

/** The first field of a dialog: what the new thing is called. Its picture stands beside it. */
export function NameField({
	label,
	picture,
	error,
	hint,
	...props
}: Parameters<typeof Input>[0] &
	Pick<FieldProps, "error" | "hint"> & { label: string; picture?: ReactNode }) {
	return (
		<BaseField.Root
			invalid={Boolean(error)}
			className="grid grid-cols-[auto_minmax(0,1fr)] items-center gap-x-3 [--spacing-tile:3.25rem]"
		>
			{picture}
			<div className="relative col-start-2">
				<BaseField.Label className="pointer-events-none absolute top-2 left-3 text-ink-quiet text-tiny leading-4 phone:left-4">
					{label}
				</BaseField.Label>
				<Input
					className="h-13 pt-4 font-strong text-lead tracking-lead placeholder:font-normal phone:h-14"
					{...props}
				/>
			</div>
			{(error ?? hint) && (
				<BaseField.Error
					match
					role={error ? "alert" : undefined}
					className={cn(
						"col-start-2 pt-1 text-tiny",
						error ? "text-danger-ink" : "text-ink-quiet",
					)}
				>
					{error ?? hint}
				</BaseField.Error>
			)}
		</BaseField.Root>
	);
}

export type AddressPart = "street" | "zip" | "city" | "country";

/** An address looks like one field and keeps its four parts, because a website asks for them one by one. */
export function AddressInput({
	value,
	onChange,
	labels,
}: {
	value: Record<AddressPart, string>;
	onChange: (value: Record<AddressPart, string>) => void;
	labels: Record<AddressPart, string>;
}) {
	const part = (name: AddressPart, className: string) => (
		<Input
			aria-label={labels[name]}
			placeholder={labels[name]}
			value={value[name]}
			onValueChange={(next) => onChange({ ...value, [name]: next })}
			className={cn("rounded-none", className)}
		/>
	);
	return (
		<div className="grid w-full grid-cols-[6rem_minmax(0,1fr)] gap-px overflow-clip rounded-in">
			{part("street", "col-span-full")}
			{part("zip", "")}
			{part("city", "")}
			{part("country", "col-span-full")}
		</div>
	);
}

/** Six digits from an email. It goes on by itself, and a pasted code fills all of them. */
export function DigitsInput({
	value,
	onChange,
	onComplete,
	label,
	isInvalid = false,
	autoFocus = false,
}: {
	value: string;
	onChange: (value: string) => void;
	onComplete?: (value: string) => void;
	label: string;
	isInvalid?: boolean;
	autoFocus?: boolean;
}) {
	return (
		<OTPField.Root
			length={6}
			value={value}
			onValueChange={onChange}
			onValueComplete={onComplete}
			aria-label={label}
			className="grid grid-cols-6 gap-1.5"
		>
			{[1, 2, 3, 4, 5, 6].map((digit) => (
				<OTPField.Input
					key={digit}
					aria-invalid={isInvalid || undefined}
					// biome-ignore lint/a11y/noAutofocus: whoever shows it asks for nothing but the code
					autoFocus={autoFocus && digit === 1}
					className={cn(
						fieldLook,
						"h-12 px-0 text-center font-strong text-big tabular-nums nth-3:mr-1 nth-4:ml-1 phone:h-13 phone:px-0",
					)}
				/>
			))}
		</OTPField.Root>
	);
}
