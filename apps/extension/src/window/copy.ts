import { goOnAfter, whenCopied } from "@bittery/app/for-extension";
import { setHostClipboard } from "@bittery/ui";
import type {
	Copy,
	FromCopyWindow,
	ToCopyWindow,
} from "../runtime/clipboard-desk";
import { CLIPBOARD_PORT, connectToRuntime } from "../runtime/wake";

async function ask(message: FromCopyWindow): Promise<ToCopyWindow> {
	const port = await connectToRuntime(CLIPBOARD_PORT);
	const answer = await new Promise<ToCopyWindow>((resolve) => {
		port.onMessage.addListener(resolve);
		port.onDisconnect.addListener(() => resolve("refused"));
		port.postMessage(message);
	});
	port.disconnect();
	return answer;
}

/** The document of the Runtime copies, because it is still there when a secret has to go again. */
async function copyInRuntime(copy: Copy): Promise<void> {
	const answer = await ask({ type: "copy", ...copy });
	if (answer !== "copied") throw new Error("The browser refused to copy.");
}

/** After a copy somebody goes to the page, and the window closes. Then it opens at the same Item. */
export async function goOnCopying(): Promise<void> {
	setHostClipboard(copyInRuntime);
	whenCopied((last) => void ask({ type: "copied", last }));
	const answer = await ask({ type: "goOn" });
	if (typeof answer === "object") goOnAfter(answer.last);
}
