export const OFFSCREEN_PAGE = "offscreen.html";
export const WAKE = "bittery:wake";

/** Opens a Port to the document that runs the Runtime, and starts that document if it is gone. */
export async function connectToRuntime(name: string) {
	if ((await chrome.runtime.sendMessage(WAKE)) !== true)
		throw new Error("The Runtime could not start.");
	return chrome.runtime.connect({ name });
}
