import { Input as BaseInput } from "@base-ui/react/input";
import {
	type ClipboardEvent,
	type KeyboardEvent,
	type Ref,
	useEffect,
	useRef,
} from "react";
import { cn } from "../lib/utils";
import { RemovableMark } from "./chooser";

/**
 * Several short texts that somebody writes one after the other, like addresses. Each becomes a mark of
 * its own with Enter, a comma, a space, or when somebody leaves the field.
 */
export function MarksInput({
	values,
	onRemove,
	removeLabel,
	text,
	onTextChange,
	onTake,
	isList,
	ref,
	className,
	...props
}: Omit<BaseInput.Props, "value" | "onValueChange" | "ref"> & {
	values: readonly string[];
	onRemove: (value: string) => void;
	removeLabel: (value: string) => string;
	/** What is written and no mark yet. */
	text: string;
	onTextChange: (text: string) => void;
	/** Makes marks of this text. A space may also belong to it, so it only tries. */
	onTake: (text: string, how: "end" | "space") => void;
	/** Whether a pasted text is more than one word of it. */
	isList: (pasted: string) => boolean;
	ref?: Ref<HTMLInputElement>;
}) {
	const field = useRef<HTMLDivElement>(null);
	const latest = useRef({ text, onTake });
	latest.current = { text, onTake };
	const afterPress = useAfterPress();
	const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
		if (event.key === "Enter" && text.trim() !== "") {
			// With nothing written, Enter sends the form.
			event.preventDefault();
			onTake(text, "end");
		} else if (event.key === "Backspace" && text === "") {
			const last = values.at(-1);
			if (last !== undefined) onRemove(last);
		}
	};
	const onPaste = (event: ClipboardEvent<HTMLInputElement>) => {
		const pasted = event.clipboardData.getData("text");
		if (!isList(pasted)) return;
		event.preventDefault();
		onTake(`${text} ${pasted}`, "end");
	};
	return (
		// biome-ignore lint/a11y/noStaticElementInteractions: a click beside the marks goes to the field
		// biome-ignore lint/a11y/useKeyWithClickEvents: whoever uses keys is in the field already
		<div
			ref={field}
			onClick={({ target, currentTarget }) => {
				if (target === currentTarget)
					currentTarget.querySelector("input")?.focus();
			}}
			className={cn(
				"flex max-h-44 min-h-10 w-full min-w-0 cursor-text flex-wrap items-center gap-1 overflow-y-auto rounded-in bg-well p-1.5 shadow-well transition-shadow focus-within:shadow-ring has-[[data-invalid]]:shadow-[inset_0_0_0_1.5px_var(--color-danger-ink)] phone:min-h-12",
				className,
			)}
		>
			{values.map((value) => (
				<RemovableMark
					key={value}
					removeLabel={removeLabel(value)}
					onRemove={() => onRemove(value)}
				>
					{value}
				</RemovableMark>
			))}
			<BaseInput
				ref={ref}
				autoComplete="off"
				spellCheck={false}
				value={text}
				onValueChange={(next) => {
					if (/[,;]$/.test(next)) onTake(next, "end");
					else if (/\s$/.test(next)) onTake(next, "space");
					else onTextChange(next);
				}}
				onKeyDown={onKeyDown}
				onPaste={onPaste}
				onBlur={() =>
					afterPress(() => {
						const { text, onTake } = latest.current;
						if (text.trim() !== "") onTake(text, "end");
					})
				}
				className="h-7 min-w-32 flex-1 bg-transparent px-1.5 text-ink outline-none placeholder:text-ink-quiet phone:h-9 phone:px-2.5"
				{...props}
			/>
		</div>
	);
}

/**
 * Whoever clicks on something below leaves this field first. A new mark would move it away between the
 * press and the release, and the click would hit nothing. So what moves the page waits for the click.
 */
function useAfterPress() {
	const isPressed = useRef(false);
	const waiting = useRef<(() => void) | null>(null);
	useEffect(() => {
		const press = () => {
			isPressed.current = true;
		};
		const release = () => {
			isPressed.current = false;
			const work = waiting.current;
			waiting.current = null;
			// The click itself only follows on this event.
			if (work) setTimeout(work);
		};
		document.addEventListener("mousedown", press, true);
		document.addEventListener("mouseup", release, true);
		return () => {
			document.removeEventListener("mousedown", press, true);
			document.removeEventListener("mouseup", release, true);
		};
	}, []);
	return (work: () => void) => {
		if (isPressed.current) waiting.current = work;
		else work();
	};
}
