/** What Core writes begins like this, wherever it stands. */
const IN_TEXT = /bittery:emergency-kit\?\S+/;

/**
 * The text that Bittery put into the file of a kit, or `null` if there is none. The file stays on this
 * Device, and Core decides whether the text is a kit.
 */
export async function textInKitFile(file: File): Promise<string | null> {
	const bytes = new Uint8Array(await file.arrayBuffer());
	const isPdf = new TextDecoder()
		.decode(bytes.subarray(0, 1024))
		.includes("%PDF-");
	if (!isPdf) return IN_TEXT.exec(new TextDecoder().decode(bytes))?.[0] ?? null;
	const { PDFDocument } = await import("pdf-lib");
	const document = await PDFDocument.load(bytes, { updateMetadata: false });
	return IN_TEXT.exec(document.getKeywords() ?? "")?.[0] ?? null;
}

/** What a camera sees right now, or `null` if no code is in the picture. */
export async function loadCodeReader(): Promise<
	(picture: ImageData) => string | null
> {
	const { default: decodeQR } = await import("qr/decode.js");
	return (picture) => {
		try {
			return decodeQR(picture);
		} catch {
			return null;
		}
	};
}
