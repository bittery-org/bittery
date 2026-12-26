import { Field as BaseField } from "@base-ui/react/field";
import { OTPField } from "@base-ui/react/otp-field";
import { type ComponentProps, type ReactNode, useId } from "react";
import { IconCircleAlert } from "../icons";
import { cn } from "../lib/utils";
import { fieldLook, Input } from "./input";
import { Switch } from "./switch";

interface FieldProps {
	/** What it is called. A field that somebody names themselves gives a `LabelInput` here. */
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
	/**
	 * Behind the field, like the button that takes the line away. A form with such buttons can set
	 * `--form-aside`, so that the fields without one end at the same place.
	 */
	aside?: ReactNode;
	className?: string;
}

const lineWord = "text-ink-quiet text-small leading-5";
const lineHint =
	"col-start-2 pt-1 text-pretty text-ink-quiet text-small leading-4.5 group-data-tall/field:col-start-1 group-data-tall/field:px-0 group-data-tall/field:pt-1.5 group-data-tall/field:text-tiny phone:col-start-1 phone:px-4 phone:group-not-data-tall/field:py-0.5 phone:group-[[data-word-inside]:not([data-tall])]/field:pt-2";

const lineLook =
	"group/field relative grid min-h-9 grid-cols-[var(--form-label,8.5rem)_minmax(0,1fr)] items-center phone:grid-cols-1";

/**
 * One line of a form: what it is called, the field, and below what there is to say. The words and what
 * somebody writes have the same two columns as in an open Item: the field appears around the value. On
 * the phone the word stands inside the field.
 */
export function Field({
	label,
	hint,
	error,
	children,
	wordAbove = false,
	isTall = false,
	aside,
	className,
}: FieldProps) {
	const hasWordInside = typeof label === "string" && !wordAbove;
	return (
		<BaseField.Root
			invalid={Boolean(error)}
			data-word-inside={hasWordInside ? "" : undefined}
			data-tall={isTall ? "" : undefined}
			className={cn(
				lineLook,
				wordAbove && "items-start",
				!hasWordInside && "phone:gap-1.5",
				isTall && "grid-cols-1",
				className,
			)}
		>
			{typeof label === "string" ? (
				<BaseField.Label
					className={cn(
						lineWord,
						wordAbove
							? "self-start pt-2 phone:pt-0"
							: "phone:pointer-events-none phone:absolute phone:top-2 phone:left-4 phone:z-1 phone:text-tiny phone:leading-4",
						isTall &&
							"pointer-events-none absolute top-2 left-4 z-1 text-tiny leading-4",
					)}
				>
					{label}
				</BaseField.Label>
			) : (
				label
			)}
			<FieldBody wordAbove={wordAbove} aside={aside}>
				{children}
			</FieldBody>
			{hint && !error && (
				<BaseField.Description render={<div />} className={lineHint}>
					{hint}
				</BaseField.Description>
			)}
			{error && (
				<BaseField.Error
					match
					role="alert"
					className={cn(
						lineHint,
						"flex animate-rise gap-1.5 text-danger-ink [&_svg]:mt-0.5 [&_svg]:size-3.5",
					)}
				>
					<IconCircleAlert />
					{error}
				</BaseField.Error>
			)}
		</BaseField.Root>
	);
}

/**
 * The same line for several controls that belong together, like the parts of an address or a choice.
 * Each of them has a name of its own, and the word is the name of the group.
 */
export function FieldGroup({
	label,
	hint,
	children,
	aside,
	hasLines = false,
	className,
}: Omit<FieldProps, "error" | "wordAbove"> & {
	label: string;
	/** They stand below each other, so the word belongs beside the first of them. */
	hasLines?: boolean;
}) {
	const id = useId();
	return (
		// biome-ignore lint/a11y/useSemanticElements: a fieldset cannot have the columns of the other lines
		<div
			role="group"
			aria-labelledby={id}
			className={cn(
				lineLook,
				"phone:gap-1.5",
				hasLines && "items-start",
				className,
			)}
		>
			<span id={id} className={cn(lineWord, hasLines && "pt-2 phone:pt-0")}>
				{label}
			</span>
			<FieldBody wordAbove={hasLines} aside={aside}>
				{children}
			</FieldBody>
			{hint && <div className={lineHint}>{hint}</div>}
		</div>
	);
}

function FieldBody({
	children,
	wordAbove,
	aside,
}: Pick<FieldProps, "children" | "wordAbove" | "aside">) {
	return (
		<div
			className={cn(
				"-ml-inset flex min-w-0 items-center gap-1.5 group-data-tall/field:ml-0 phone:ml-0",
				wordAbove && "items-start",
				!aside && "mr-(--form-aside,0px) phone:mr-0",
			)}
		>
			{children}
			{aside && (
				<div
					data-slot="field-aside"
					className="flex h-9 shrink-0 items-center phone:h-11"
				>
					{aside}
				</div>
			)}
		</div>
	);
}

/** On or off, in the same two columns. The note says what it means as it is now. */
export function SwitchField({
	label,
	note,
	...props
}: Parameters<typeof Switch>[0] & { label: string; note?: ReactNode }) {
	const id = useId();
	return (
		<label
			htmlFor={id}
			className="grid min-h-9 cursor-pointer grid-cols-[var(--form-label,8.5rem)_auto_minmax(0,1fr)] items-center text-ink-quiet text-small phone:grid-cols-[minmax(0,1fr)_auto]"
		>
			{label}
			<Switch id={id} className="-ml-inset phone:ml-0" {...props} />
			<span className="pl-2 phone:hidden">{note}</span>
		</label>
	);
}

/** The name of a field that somebody makes themselves. Looks like a word until somebody points at it. */
export function LabelInput(props: ComponentProps<"textarea">) {
	return (
		<textarea
			rows={1}
			spellCheck={false}
			className={cn(
				lineWord,
				"field-sizing-content block rounded-in bg-well px-inset shadow-well outline-none placeholder:text-ink-quiet focus:shadow-ring -ml-inset min-h-tap w-[calc(100%+var(--spacing-inset))] resize-none overflow-hidden py-1.5 pr-5 leading-4.5 not-hover:not-focus:not-placeholder-shown:bg-transparent not-hover:not-focus:not-placeholder-shown:shadow-none hover:text-ink-soft focus:text-ink phone:ml-0 phone:min-h-0 phone:px-0 phone:py-1 phone:text-row phone:leading-5.5 phone:w-[calc(100%/0.875)] phone:origin-left phone:scale-[0.875] phone:shadow-none",
			)}
			onKeyDown={(event) => {
				// A name has one line, however long it is.
				if (event.key === "Enter") event.preventDefault();
			}}
			{...props}
		/>
	);
}

const nameHint =
	"col-start-2 pt-1 text-pretty text-ink-quiet text-small leading-4.5 phone:col-span-2 phone:col-start-1 phone:pt-3";

/** The first field of a dialog: what the new thing is called. Its picture stands where the words of the form stand. */
export function NameField({
	label,
	picture,
	error,
	hint,
	isLow = false,
	...props
}: Parameters<typeof Input>[0] &
	Pick<FieldProps, "error" | "hint"> & {
		label: string;
		picture?: ReactNode;
		/** Where there is little room the picture says enough, and the word is only for a screen reader. */
		isLow?: boolean;
	}) {
	return (
		<BaseField.Root
			invalid={Boolean(error)}
			className={cn(
				"group/field grid",
				!isLow && "mb-1",
				"phone:mt-1 phone:mb-1.5 grid-cols-[var(--form-label,8.5rem)_minmax(0,1fr)] items-center phone:grid-cols-[auto_minmax(0,1fr)] phone:gap-x-3",
			)}
		>
			<div className="flex">{picture}</div>
			<div className="relative col-start-2 -ml-inset phone:ml-0">
				<BaseField.Label
					className={
						isLow
							? "sr-only"
							: "pointer-events-none absolute top-2 left-3 text-ink-quiet text-tiny leading-4 phone:left-4"
					}
				>
					{label}
				</BaseField.Label>
				<Input
					className={cn(
						"font-strong placeholder:font-normal",
						isLow
							? "h-wide text-value"
							: "h-13 pt-4 text-lead tracking-lead phone:h-14",
					)}
					{...props}
				/>
			</div>
			{hint && !error && (
				<BaseField.Description render={<div />} className={nameHint}>
					{hint}
				</BaseField.Description>
			)}
			{error && (
				<BaseField.Error
					match
					role="alert"
					className={cn(
						nameHint,
						"flex animate-rise gap-1.5 text-danger-ink [&_svg]:mt-0.5 [&_svg]:size-3.5",
					)}
				>
					<IconCircleAlert />
					{error}
				</BaseField.Error>
			)}
		</BaseField.Root>
	);
}

const ADDRESS_PARTS = ["street", "zip", "city", "state", "country"] as const;
type AddressParts = Record<(typeof ADDRESS_PARTS)[number], string>;

/** An address looks like one field and keeps its parts, because a website asks for them one by one. */
export function AddressInput({
	value,
	onChange,
	labels,
	hasState = false,
	autoFocus,
}: {
	value: AddressParts;
	onChange: (part: Partial<AddressParts>) => void;
	labels: AddressParts;
	/** Only few countries have one in their addresses. */
	hasState?: boolean;
	autoFocus?: boolean;
}) {
	return (
		<div className="grid w-full grid-cols-[6rem_minmax(0,1fr)] gap-px overflow-clip rounded-in">
			{ADDRESS_PARTS.filter((part) => part !== "state" || hasState).map(
				(part) => (
					<Input
						key={part}
						aria-label={labels[part]}
						placeholder={labels[part]}
						value={value[part]}
						onValueChange={(next) => onChange({ [part]: next })}
						autoFocus={autoFocus && part === "street"}
						className={cn(
							"rounded-none",
							part !== "zip" && part !== "city" && "col-span-full",
						)}
					/>
				),
			)}
		</div>
	);
}

/** Six digits from an email. It goes on by itself, and a pasted code fills all of them. */
export function DigitsInput({
	value,
	onChange,
	label,
	isInvalid = false,
}: {
	value: string;
	onChange: (value: string) => void;
	label: string;
	isInvalid?: boolean;
}) {
	return (
		<OTPField.Root
			length={6}
			value={value}
			onValueChange={onChange}
			aria-label={label}
			className="grid grid-cols-6 gap-1.5"
		>
			{[1, 2, 3, 4, 5, 6].map((digit) => (
				<OTPField.Input
					key={digit}
					aria-invalid={isInvalid || undefined}
					// biome-ignore lint/a11y/noAutofocus: whoever shows it asks for nothing but the code
					autoFocus={digit === 1}
					className={cn(
						fieldLook,
						"h-12 px-0 text-center font-strong text-big tabular-nums nth-3:mr-1 nth-4:ml-1 phone:h-13 phone:px-0",
					)}
				/>
			))}
		</OTPField.Root>
	);
}
