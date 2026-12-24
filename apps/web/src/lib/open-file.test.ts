import { afterEach, expect, mock, test } from "bun:test";

const saved: string[] = [];
mock.module("@bittery/app", () => ({
	saveFile: (_bytes: Uint8Array, name: string) => saved.push(name),
}));
const opened: string[] = [];
URL.createObjectURL = (source) => {
	opened.push((source as Blob).type);
	return "blob:test";
};
Object.assign(globalThis, { window: { open: () => null } });
const { openFile } = await import("./open-file");

afterEach(() => {
	saved.length = 0;
	opened.length = 0;
});

test("a picture and a PDF open as what their name says, never as a page", () => {
	const page = new TextEncoder().encode("<script>alert(1)</script>");
	openFile(page, "photo.PNG");
	openFile(page, "contract.pdf");
	expect(opened).toEqual(["image/png", "application/pdf"]);
	expect(saved).toEqual([]);
});

test("everything that could run a script is saved instead", () => {
	for (const name of ["logo.svg", "page.html", "notes.txt", "no-ending"])
		openFile(new Uint8Array(), name);
	expect(opened).toEqual([]);
	expect(saved).toEqual(["logo.svg", "page.html", "notes.txt", "no-ending"]);
});
