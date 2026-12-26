type SaveFile = (content: Blob, name: string) => Promise<boolean>;

let saveInHost: SaveFile | null = null;

/** For a host that asks where a file goes. A browser puts it where it puts downloads. */
export function setHostSaveFile(save: SaveFile | null) {
	saveInHost = save;
}

/**
 * Saves a file that somebody has just decrypted. The answer is `false` when they were asked where it
 * goes and changed their mind.
 */
export async function saveFile(
	content: Uint8Array<ArrayBuffer> | Blob,
	name: string,
): Promise<boolean> {
	const file = content instanceof Blob ? content : new Blob([content]);
	if (saveInHost) return saveInHost(file, name);
	const url = URL.createObjectURL(file);
	const link = document.createElement("a");
	link.href = url;
	link.download = name;
	document.body.append(link);
	link.click();
	link.remove();
	setTimeout(() => URL.revokeObjectURL(url), 60_000);
	return true;
}
