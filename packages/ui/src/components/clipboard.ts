import type { CompiledMessages } from "@bittery/i18n";
import { toast } from "./sonner";

const CLEAR_AFTER_MS = 30_000;

/**
 * No browser writes the clipboard without the focus, and most of them also want a fresh
 * click or key press. So a value that is due is cleared at the first of these that will do.
 */
const RETRY_EVENTS = ["focus", "click", "keyup"] as const;

/** What Bittery copied last and still has to clear. */
interface CopiedValue {
	/** Kept only if the page may read the clipboard, to see whether it is still there. */
	text: string | null;
	isDue: boolean;
}

let copied: CopiedValue | null = null;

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
	const value = copied;
	if (!value?.isDue) return;
	try {
		let isGone = false;
		if (value.text !== null && (await mayRead())) {
			isGone = !(await isStillThere(value.text));
		} else if (!navigator.userActivation.isActive) {
			// Chrome could answer such a write with a question to the person.
			return;
		}
		if (copied !== value) return;
		// Safari wants this right inside the click, so nothing may be awaited before it there.
		if (!isGone) await navigator.clipboard.writeText("");
		if (copied === value) copied = null;
	} catch {
		// The browser refused, so the value stays due.
	}
}

async function copy(text: string, staysOnClipboard: boolean): Promise<void> {
	const previous = copied;
	// Before the write, so that a clear which is under way cannot remove the new value.
	copied = null;
	try {
		await navigator.clipboard.writeText(text);
	} catch (error) {
		copied ??= previous;
		throw error;
	}
	if (staysOnClipboard) return;

	const value: CopiedValue = { text: null, isDue: false };
	copied = value;
	for (const event of RETRY_EVENTS) {
		window.addEventListener(event, clearIfDue, true);
	}
	setTimeout(() => {
		value.isDue = true;
		void clearIfDue();
	}, CLEAR_AFTER_MS);
	if (await mayRead()) value.text = text;
}

/**
 * Copies a value, says so, and clears it from the clipboard after 30 seconds, as soon as
 * the browser allows that. Everything that copies a secret goes through here.
 */
export async function copyWithToast(
	text: string | null | undefined,
	label: string,
	m: CompiledMessages,
	{ staysOnClipboard = false }: { staysOnClipboard?: boolean } = {},
): Promise<boolean> {
	if (!text) {
		toast.error(m.vaults_detail_items_copy_toast_empty({ label }));
		return false;
	}
	try {
		await copy(text, staysOnClipboard);
		toast.success(m.vaults_detail_items_copy_toast_success({ label }));
		return true;
	} catch {
		toast.error(m.vaults_detail_items_copy_toast_failed());
		return false;
	}
}
