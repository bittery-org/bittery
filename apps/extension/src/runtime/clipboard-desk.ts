/**
 * Copies for the small window, because that is mostly closed when a secret has to go from the clipboard.
 * Nobody can see here whether something else was copied meanwhile, so it is cleared in any case.
 *
 * For as long it also knows at which Item that was, so that the window opens there again.
 */

import type { LastCopied } from "@bittery/app/for-extension";
import type { RuntimeClient } from "@bittery/client-runtime/client";

export interface Copy {
	text: string;
	isSecret: boolean;
}

export type FromCopyWindow =
	| ({ type: "copy" } & Copy)
	/** The names of the Item and of the next value, and never a value. */
	| { type: "copied"; last: LastCopied }
	| { type: "goOn" };
export type ToCopyWindow = "copied" | "refused" | { last: LastCopied | null };

const CLEAR_AFTER_MS = 30_000;

export function createClipboardDesk(
	client: Pick<RuntimeClient, "session">,
	write: (text: string) => boolean = writeClipboard,
	clearAfterMs = CLEAR_AFTER_MS,
) {
	let clearing: ReturnType<typeof setTimeout> | undefined;
	let last: LastCopied | null = null;
	let forgetting: ReturnType<typeof setTimeout> | undefined;
	client.session().subscribe(() => {
		const { accounts } = client.session().getSnapshot();
		const account = accounts.find((it) => it.accountId === last?.accountId);
		if (account?.access !== "unlocked") last = null;
	});
	const copy = ({ text, isSecret }: Copy): ToCopyWindow => {
		if (!write(text)) return "refused";
		clearTimeout(clearing);
		if (isSecret)
			clearing = setTimeout(() => {
				clearing = undefined;
				write("");
			}, clearAfterMs);
		return "copied";
	};
	return {
		clear() {
			if (clearing !== undefined) {
				clearTimeout(clearing);
				write("");
			}
			clearTimeout(forgetting);
			last = null;
		},
		serveWindow(
			port: Pick<chrome.runtime.Port, "onMessage" | "postMessage">,
		): void {
			port.onMessage.addListener((message: FromCopyWindow) => {
				const say = (answer: ToCopyWindow) => port.postMessage(answer);
				if (message.type === "copy") return say(copy(message));
				if (message.type === "goOn") return say({ last });
				say("copied");
				last = message.last;
				clearTimeout(forgetting);
				forgetting = setTimeout(() => {
					last = null;
				}, clearAfterMs);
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
