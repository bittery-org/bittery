/** Saves a file that somebody has just decrypted, where the browser puts downloads. */
export function saveFile(content: Uint8Array | Blob, name: string) {
	const url = URL.createObjectURL(
		content instanceof Blob ? content : new Blob([content as BlobPart]),
	);
	const link = document.createElement("a");
	link.href = url;
	link.download = name;
	document.body.append(link);
	link.click();
	link.remove();
	setTimeout(() => URL.revokeObjectURL(url), 60_000);
}
