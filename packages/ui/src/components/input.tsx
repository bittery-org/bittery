import { Input as BaseInput } from "@base-ui/react/input";
import {
	type ComponentProps,
	useImperativeHandle,
	useLayoutEffect,
	useReducer,
	useRef,
} from "react";
import { cn } from "../lib/utils";

/**
 * How a field looks, for all that lets somebody write or choose. On the phone it is high enough for
 * its word, which a `Field` puts inside. A tall one has it inside at every width.
 */
export const fieldLook =
	"h-9 w-full min-w-0 rounded-in bg-well px-3 text-ink shadow-well outline-none transition-shadow placeholder:text-ink-quiet placeholder:opacity-100 focus:shadow-ring focus-visible:outline-none disabled:opacity-45 aria-invalid:shadow-[inset_0_0_0_1.5px_var(--color-danger-ink)] data-invalid:shadow-[inset_0_0_0_1.5px_var(--color-danger-ink)] phone:h-11 phone:px-4 phone:group-data-word-inside/field:h-14 phone:group-data-word-inside/field:pt-5 group-data-tall/field:h-14 group-data-tall/field:px-4 group-data-tall/field:pt-5";

export function Input({ className, ...props }: BaseInput.Props) {
	return (
		<BaseInput
			autoComplete="off"
			spellCheck={false}
			className={cn(fieldLook, className)}
			{...props}
		/>
	);
}

/**
 * An `Input` for a password, a key or the number of a card. React copies the value of every other field
 * into the document. This one has it only as its value, and still shows what its owner says.
 */
export function SilentInput({
	value,
	onChange,
	ref,
	...props
}: Omit<BaseInput.Props, "value" | "defaultValue"> & { value: string }) {
	const input = useRef<HTMLInputElement>(null);
	const [, showAgain] = useReducer((times: number) => times + 1, 0);
	useImperativeHandle(ref, () => input.current as HTMLInputElement);
	// After every render, because the owner may refuse what somebody wrote.
	useLayoutEffect(() => {
		if (input.current && input.current.value !== value)
			input.current.value = value;
	});
	return (
		<Input
			ref={input}
			onChange={(event) => {
				onChange?.(event);
				showAgain();
			}}
			{...props}
		/>
	);
}

/** Several lines. It grows with what is in it. */
export function Textarea({ className, ...props }: ComponentProps<"textarea">) {
	return (
		<BaseInput
			render={<textarea />}
			className={cn(
				fieldLook,
				"field-sizing-content h-auto min-h-20 resize-y py-2 leading-5 phone:h-auto phone:py-2.5 phone:leading-5.5",
				className,
			)}
			{...(props as BaseInput.Props)}
		/>
	);
}

const signsIn = (text: string) => text.replace(/[^\p{L}\d]/gu, "").length;

/**
 * A field that puts what somebody writes into groups, like 4242 4242 or 08 / 29. `format` gets what
 * stands there and returns it as it should stand there. The caret stays behind the same character.
 */
export function GroupedInput({
	value,
	onChange,
	format,
	...props
}: Omit<BaseInput.Props, "value" | "onChange" | "onValueChange"> & {
	value: string;
	onChange: (value: string) => void;
	format: (value: string) => string;
}) {
	const input = useRef<HTMLInputElement>(null);
	const written = useRef<number | null>(null);
	useLayoutEffect(() => {
		if (written.current === null || !input.current) return;
		let at = 0;
		for (let left = written.current; left > 0 && at < value.length; at++)
			if (/[\p{L}\d]/u.test(value[at] ?? "")) left--;
		input.current.setSelectionRange(at, at);
		written.current = null;
	});
	return (
		<SilentInput
			ref={input}
			value={value}
			onChange={({ currentTarget }) => {
				const caret =
					currentTarget.selectionStart ?? currentTarget.value.length;
				const next = format(currentTarget.value);
				// What the format puts in front moves the caret along.
				const added = Math.max(0, signsIn(next) - signsIn(currentTarget.value));
				written.current = signsIn(currentTarget.value.slice(0, caret)) + added;
				onChange(next);
			}}
			{...props}
		/>
	);
}
