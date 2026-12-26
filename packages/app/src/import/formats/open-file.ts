import JSZip, { type JSZipObject } from "jszip";
import { ImportProviderError } from "./types";

/** `accept` names the endings as a file input does: ".json,.csv". */
function checkEnding(file: File, accept: string) {
	const endings = accept.split(",");
	if (!endings.some((ending) => file.name.toLowerCase().endsWith(ending)))
		throw new ImportProviderError("unsupported-file-type", {
			format: endings.join(", "),
		});
}

export async function readText(file: File, accept: string): Promise<string> {
	checkEnding(file, accept);
	try {
		return await file.text();
	} catch {
		throw new ImportProviderError("read-export-data-failed");
	}
}

export function parseJson(text: string): unknown {
	try {
		return JSON.parse(text);
	} catch {
		throw new ImportProviderError("invalid-export-data-json");
	}
}

/** The JSON in the one file of an archive that `find` chooses. */
export async function readArchive(
	file: File,
	accept: string,
	find: (files: JSZipObject[]) => JSZipObject | undefined,
): Promise<unknown> {
	checkEnding(file, accept);
	let archive: JSZip;
	try {
		archive = await JSZip.loadAsync(await file.arrayBuffer());
	} catch {
		throw new ImportProviderError("archive-read-failed");
	}
	const entry = find(Object.values(archive.files).filter(({ dir }) => !dir));
	if (!entry) throw new ImportProviderError("missing-export-data");
	let text: string;
	try {
		text = await entry.async("string");
	} catch {
		throw new ImportProviderError("read-export-data-failed");
	}
	return parseJson(text);
}
