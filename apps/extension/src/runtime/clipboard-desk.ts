/**
 * Copies for the small window, because that is mostly closed when a secret has to go from the clipboard.
 * Nobody can see here whether something else was copied meanwhile, so it is cleared in any case.
 */

export interface Copy {
	text: string;
	isSecret: boolean;
}

export type ToCopyWindow = "copied" | "refused";

const CLEAR_AFTER_MS = 30_000;

export function createClipboardDesk(
	write: (text: string) => boolean = writeClipboard,
	clearAfterMs = CLEAR_AFTER_MS,
) {
	let clearing: ReturnType<typeof setTimeout> | undefined;
	return {
		serveWindow(
			port: Pick<chrome.runtime.Port, "onMessage" | "postMessage">,
		): void {
			port.onMessage.addListener(({ text, isSecret }: Copy) => {
				const isCopied = write(text);
				if (isCopied) {
					clearTimeout(clearing);
					if (isSecret) clearing = setTimeout(() => write(""), clearAfterMs);
				}
				port.postMessage((isCopied ? "copied" : "refused") as ToCopyWindow);
			});
		},
	};
}

/** A document that nobody sees never has the focus, and `navigator.clipboard` wants it. */
function writeClipboard(text: string): boolean {
	let isWritten = false;
	const put = (event: ClipboardEvent) => {
		event.preventDefault();
		event.clipboardData?.setData("text/plain", text);
		isWritten = event.clipboardData !== null;
	};
	document.addEventListener("copy", put, { once: true });
	const isAllowed = document.execCommand("copy");
	document.removeEventListener("copy", put);
	return isAllowed && isWritten;
}
