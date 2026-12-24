export const OFFSCREEN_PAGE = "offscreen.html";
export const WAKE = "bittery:wake";
export const PASSKEY_PORT = "bittery:passkey";
export const FILL_PORT = "bittery:fill";
export const FILL_WINDOW_PORT = "bittery:fill-window";
export const CLIPBOARD_PORT = "bittery:clipboard";
export const LIST_PORT = "bittery:list";
export const LIST_FRAME_PORT = "bittery:list-frame";
/** The only page of the Extension that a website can put into a frame. */
export const LIST_PAGE = "list.html";

/** What the document of the Runtime cannot do itself: Chrome gives it nothing but messages. */
export interface OpenWindow {
	type: "bittery:open-window";
	tabId: number;
}

/** Opens a Port to the document that runs the Runtime, and starts that document if it is gone. */
export async function connectToRuntime(name: string) {
	if ((await chrome.runtime.sendMessage(WAKE)) !== true)
		throw new Error("The Runtime could not start.");
	return chrome.runtime.connect({ name });
}
