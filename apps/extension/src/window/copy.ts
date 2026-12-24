import type { Copy, ToCopyWindow } from "../runtime/clipboard-desk";
import { CLIPBOARD_PORT, connectToRuntime } from "../runtime/wake";

/** The document of the Runtime copies, because it is still there when a secret has to go again. */
export async function copyInRuntime(copy: Copy): Promise<void> {
	const port = await connectToRuntime(CLIPBOARD_PORT);
	const answer = await new Promise<ToCopyWindow>((resolve) => {
		port.onMessage.addListener(resolve);
		port.onDisconnect.addListener(() => resolve("refused"));
		port.postMessage(copy);
	});
	port.disconnect();
	if (answer !== "copied") throw new Error("The browser refused to copy.");
}
