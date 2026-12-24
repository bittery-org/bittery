/** Saves a file that somebody has just decrypted, where the browser puts downloads. */
export function saveFile(bytes: Uint8Array, name: string) {
	const url = URL.createObjectURL(new Blob([bytes as BlobPart]));
	const link = document.createElement("a");
	link.href = url;
	link.download = name;
	document.body.append(link);
	link.click();
	link.remove();
	setTimeout(() => URL.revokeObjectURL(url), 60_000);
}
