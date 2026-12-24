import { useSyncExternalStore } from "react";
import { announce } from "./announce";

/** How long a secret stays on the clipboard, and how long a button says "Copied". */
const CLEAR_AFTER_MS = 30_000;
const SHOW_COPIED_MS = 2_000;

/**
 * No browser writes the clipboard without the focus, and most of them also want a fresh
 * click or key press. So a value that is due is cleared at the first of these that will do.
 */
const RETRY_EVENTS = ["focus", "click", "keyup"] as const;

/** A secret that Bittery copied and still has to clear. */
interface CopiedSecret {
	place: string;
	until: number;
	/** Kept only if the page may read the clipboard, to see whether it is still there. */
	text: string | null;
	isDue: boolean;
}

export interface CopyOptions {
	/**
	 * Passwords, codes, numbers of a card, keys and links are cleared after 30 seconds. User names,
	 * websites, names and dates stay.
	 */
	isSecret: boolean;
	/** What was copied, for a screen reader: "Password copied". */
	announcement?: string;
	/** Says where it was copied, so that this place can show it. */
	place?: string;
}

type WriteClipboard = (copy: {
	text: string;
	isSecret: boolean;
}) => Promise<void>;

let writeInHost: WriteClipboard | null = null;

/**
 * For a host that writes the clipboard itself and clears a secret by itself, whether somebody looks
 * at the window or not. A browser can do neither.
 */
export function setHostClipboard(write: WriteClipboard | null) {
	writeInHost = write;
}

let secret: CopiedSecret | null = null;
let justCopied: string | null = null;
let showsCopied: ReturnType<typeof setTimeout> | undefined;
let seconds: ReturnType<typeof setInterval> | undefined;
const listeners = new Set<() => void>();
const changed = () => {
	for (const listener of listeners) listener();
};
const subscribe = (listener: () => void) => {
	listeners.add(listener);
	return () => {
		listeners.delete(listener);
	};
};

function setSecret(next: CopiedSecret | null) {
	secret = next;
	clearInterval(seconds);
	if (next) seconds = setInterval(changed, 1000);
	changed();
}

/** Whether the page may use the clipboard freely already. This never asks the person. */
async function mayRead(): Promise<boolean> {
	try {
		const permission = await navigator.permissions.query({
			name: "clipboard-read" as PermissionName,
		});
		return permission.state === "granted";
	} catch {
		// Firefox and Safari do not know this permission.
		return false;
	}
}

/** Windows gives line breaks back as `\r\n`. */
async function isStillThere(text: string): Promise<boolean> {
	const current = await navigator.clipboard.readText();
	return current.replaceAll("\r\n", "\n") === text.replaceAll("\r\n", "\n");
}

/**
 * Without the permission to read, nobody can tell whether another app has copied something
 * since. The clipboard is cleared then too: losing that is better than leaving a secret.
 */
async function clearIfDue(): Promise<void> {
	const value = secret;
	if (!value?.isDue) return;
	if (writeInHost) return setSecret(null);
	try {
		let isGone = false;
		if (value.text !== null && (await mayRead())) {
			isGone = !(await isStillThere(value.text));
		} else if (!navigator.userActivation.isActive) {
			// Chrome could answer such a write with a question to the person.
			return;
		}
		if (secret !== value) return;
		// Safari wants this right inside the click, so nothing may be awaited before it there.
		if (!isGone) await navigator.clipboard.writeText("");
		if (secret === value) setSecret(null);
	} catch {
		// The browser refused, so the value stays due.
	}
}

/**
 * Copies a value. A secret leaves the clipboard after 30 seconds, as soon as the browser allows that.
 * Everything that copies goes through here. Rejects when the browser refuses.
 */
export async function copyText(
	text: string,
	{ isSecret, announcement, place = "" }: CopyOptions,
): Promise<void> {
	const previous = secret;
	// Before the write, so that a clear which is under way cannot remove the new value.
	secret = null;
	try {
		if (writeInHost) await writeInHost({ text, isSecret });
		else await navigator.clipboard.writeText(text);
	} catch (error) {
		secret ??= previous;
		throw error;
	}
	if (announcement) announce(announcement);
	justCopied = place;
	clearTimeout(showsCopied);
	showsCopied = setTimeout(() => {
		justCopied = null;
		changed();
	}, SHOW_COPIED_MS);
	if (!isSecret) return setSecret(null);

	const value: CopiedSecret = {
		place,
		until: Date.now() + CLEAR_AFTER_MS,
		text: null,
		isDue: false,
	};
	setSecret(value);
	for (const event of RETRY_EVENTS) {
		window.addEventListener(event, clearIfDue, true);
	}
	setTimeout(() => {
		value.isDue = true;
		void clearIfDue();
	}, CLEAR_AFTER_MS);
	if (!writeInHost && (await mayRead())) value.text = text;
}

/** Whether something was copied at this place a moment ago. */
export function useJustCopied(place: string): boolean {
	return useSyncExternalStore(
		subscribe,
		() => justCopied !== null && justCopied === place,
		() => false,
	);
}

/** Until when a secret from this place stays on the clipboard. Nothing if there is none. */
export function useSecretUntil(place: string): number | null {
	return useSyncExternalStore(
		subscribe,
		() => (secret?.place === place ? secret.until : null),
		() => null,
	);
}

/**
 * The seconds until then. Zero when the time is over, and in a browser while the page is in the
 * background: it only lets the clipboard be cleared once somebody comes back.
 */
export function useSecondsUntil(until: number): number {
	return useSyncExternalStore(
		subscribe,
		() =>
			writeInHost || document.hasFocus()
				? Math.max(0, Math.ceil((until - Date.now()) / 1000))
				: 0,
		() => 0,
	);
}
