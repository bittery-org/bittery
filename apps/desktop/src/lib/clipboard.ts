import type { copyToClipboard } from "./tauri-commands";

/**
 * The shared pages copy with the clipboard of the browser. Here that goes to the Tauri process,
 * which keeps a secret out of histories and clears it. They do not say what is no secret, so
 * everything counts as one. A page of Desktop itself calls `copyToClipboard` and says it.
 */
export function copyThroughTauri(
	clipboard: Pick<Clipboard, "writeText">,
	copy: typeof copyToClipboard,
): void {
	clipboard.writeText = async (text) => {
		// The pages clear after a while without knowing whether something else was copied since.
		if (text) await copy({ text, isSecret: true });
	};
}
