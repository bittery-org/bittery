import { saveFile } from "@bittery/app";

/**
 * What a browser shows by itself. No SVG and never without a type: a page that somebody has named
 * `photo.png` would otherwise open as a page, with the address of Bittery.
 */
const SHOWN_BY_BROWSER: Record<string, string> = {
	png: "image/png",
	jpg: "image/jpeg",
	jpeg: "image/jpeg",
	gif: "image/gif",
	webp: "image/webp",
	pdf: "application/pdf",
};

/** Opens what a browser can show in a new tab, and saves everything else. */
export async function openFile(
	bytes: Uint8Array<ArrayBuffer>,
	name: string,
): Promise<void> {
	const type = SHOWN_BY_BROWSER[name.split(".").pop()?.toLowerCase() ?? ""];
	if (!type) return void (await saveFile(bytes, name));
	const url = URL.createObjectURL(new Blob([bytes], { type }));
	window.open(url, "_blank", "noopener,noreferrer");
	setTimeout(() => URL.revokeObjectURL(url), 60_000);
}
