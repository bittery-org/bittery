import type { NEXT_STEP } from "./fill-messages";
import type { LIST_AGAIN } from "./list-messages";
import type { HAS_PASSWORD_FIELD, SHOW_QUESTION } from "./save-messages";
import type { AtField } from "./shortcut-messages";

export const OFFSCREEN_PAGE = "offscreen.html";
export const WAKE = "bittery:wake";
export const PASSKEY_PORT = "bittery:passkey";
export const FILL_PORT = "bittery:fill";
export const FILL_WINDOW_PORT = "bittery:fill-window";
export const CLIPBOARD_PORT = "bittery:clipboard";
export const SHOWN_PORT = "bittery:shown";
export const LIST_PORT = "bittery:list";
export const SAVE_PORT = "bittery:save";
export const LIST_FRAME_PORT = "bittery:list-frame";
export const APP_WINDOW_PORT = "bittery:app-window";
/**
 * From the desktop app through the service worker. The service worker opens it, because a Port that somebody
 * else opens would reach it as well, and then nobody noticed any more that the Runtime is gone.
 */
export const APP_PORT = "bittery:app:";
/** In place of a message of the app: no app is connected to this browser. */
export const NO_APP = "bittery:no-app";
/** Only pages of the Extension hear this channel. */
export const CLOSE_WINDOW = "bittery:close-window";
/** The only page of the Extension that a website can put into a frame. */
export const LIST_PAGE = "list.html";

/** What the document of the Runtime cannot do itself: Chrome gives it nothing but messages. */
export interface OpenWindow {
	type: "bittery:open-window";
	tabId: number;
}

/** What somebody sees in this tab now. The answer is the address of the picture. */
export interface TakePicture {
	type: "bittery:take-picture";
	tabId: number;
	origin: string;
}

/** An exclamation mark at the sign of Bittery in this tab, where no page can see it. */
export interface ShowHint {
	type: "bittery:show-hint";
	tabId: number;
	isThere: boolean;
}

/** Asks for a Port with this name behind `APP_PORT`. No website can know it. */
export interface OpenApp {
	type: "bittery:open-app";
	name: string;
}

/** Asks the page in a tab something, for the document of the Runtime. */
export interface AskTab {
	type: "bittery:ask-tab";
	tabId: number;
	question:
		| typeof HAS_PASSWORD_FIELD
		| typeof SHOW_QUESTION
		| typeof NEXT_STEP
		| typeof LIST_AGAIN
		| AtField;
}

/** `null` when the tab is gone or shows nothing that Bittery can talk to. */
export type TabAnswer = { address: string; answer: unknown } | null;

/** Opens a Port to the document that runs the Runtime, and starts that document if it is gone. */
export async function connectToRuntime(name: string) {
	if ((await chrome.runtime.sendMessage(WAKE)) !== true)
		throw new Error("The Runtime could not start.");
	return chrome.runtime.connect({ name });
}
