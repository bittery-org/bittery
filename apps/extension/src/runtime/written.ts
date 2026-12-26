/**
 * Whether a person, the browser or Bittery has filled in a field. A page can write there as well, and its
 * events look like those of a person. So a key counts only for the letter that is on it.
 */

/** What stood there after a person had written something, or Bittery. */
const written = new WeakMap<EventTarget, string>();

export function watchWriting(): void {
	/** What the next change brings along. `null` where only the change itself says it. */
	let piece: string | null = "";
	let isDead = false;
	const listen = <Type extends "keydown" | "paste" | "input">(
		type: Type,
		act: (event: DocumentEventMap[Type]) => void,
	) =>
		document.addEventListener(
			type,
			(event) => event.isTrusted && act(event),
			true,
		);
	listen("keydown", ({ key, ctrlKey, metaKey, altKey }) => {
		// The letter with an accent comes with the key after it.
		const isMade = isDead || key === "Process" || key === "Unidentified";
		isDead = key === "Dead";
		const isCommand = (ctrlKey || metaKey) && !altKey;
		piece = isDead || isMade ? null : key.length > 1 || isCommand ? "" : key;
	});
	listen("paste", ({ clipboardData }) => {
		piece = clipboardData?.getData("text").replace(/[\r\n]/g, "") ?? "";
	});
	listen("input", (event) => {
		const [field] = event.composedPath();
		if (!(field instanceof HTMLInputElement)) return;
		const text = piece ?? (event as InputEvent).data?.slice(0, 2) ?? "";
		piece = "";
		const { value } = field;
		const isTheirs =
			field.matches(":autofill") ||
			isEdit(written.get(field) ?? "", value, text);
		if (isTheirs) written.set(field, value);
		else written.delete(field);
	});
}

/** Whether `after` is `before` with this piece in it, perhaps in place of something else. */
export function isEdit(before: string, after: string, piece: string): boolean {
	for (let at = 0; at + piece.length <= after.length; at++) {
		const rest = after.length - at - piece.length;
		if (
			at + rest <= before.length &&
			after.startsWith(piece, at) &&
			before.startsWith(after.slice(0, at)) &&
			before.endsWith(after.slice(at + piece.length))
		)
			return true;
	}
	return false;
}

/** Bittery has put this there. */
export const noteFilled = (field: EventTarget, value: string) =>
	void written.set(field, value);

export const isWritten = (field: Element & { value: string }): boolean =>
	field.matches(":autofill") || written.get(field) === field.value;
