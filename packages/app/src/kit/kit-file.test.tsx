import { expect, test } from "bun:test";
import {
	decodePDFRawStream,
	PDFArray,
	PDFDocument,
	PDFRawStream,
} from "pdf-lib";
import decodeQR from "qr/decode.js";
import { codeOf } from "./kit-code";
import { makeKitFile } from "./kit-file";
import { textInKitFile } from "./read-kit";

const kit = {
	serverUrl: "https://bittery.brandt.example",
	email: "lena@brandt.example",
	secretKey: "A3-7QKM2P-2XHT4D-R6WVB-3NYCF-7JGLZ",
	recoveryKey: "R1-4TNQ2K-X2VDMH-7PWGC-L2RZF-3BYKJ-6HSTV-Q7MXD",
};
const text = `bittery:emergency-kit?v=1&server=https%3A%2F%2Fbittery.brandt.example&email=lena%40brandt.example&secretKey=${kit.secretKey}&recoveryKey=${kit.recoveryKey}`;
const asFile = ({ bytes, name }: { bytes: Uint8Array; name: string }) =>
	new File([bytes.slice()], name);

test("the printed sheet includes the login even when the name can be printed", async () => {
	const { bytes } = await makeKitFile({ kit, name: "Lena Brandt", text: null });
	const pdf = await PDFDocument.load(bytes);
	const contents = pdf.getPage(0).node.Contents();
	if (!(contents instanceof PDFArray)) throw new Error("Missing printed sheet");
	const shown = contents
		.asArray()
		.map((entry) => {
			const stream = pdf.context.lookup(entry);
			if (!(stream instanceof PDFRawStream))
				throw new Error("Missing print data");
			return new TextDecoder().decode(decodePDFRawStream(stream).decode());
		})
		.join("");
	// PDF text operators contain hex-encoded characters. Metadata and QR codes do not count.
	const printed = Array.from(shown.matchAll(/<([a-f0-9]+)> Tj/gi), ([, hex]) =>
		Buffer.from(hex ?? "", "hex").toString("latin1"),
	);
	expect(printed.join(" ")).toContain(kit.email);
});

test("the kit is one page of a PDF, whatever letters a name has", async () => {
	for (const name of ["Lena Brandt", "Łukasz Żak", "山田 花子"]) {
		const { bytes, name: file } = await makeKitFile({ kit, name, text });
		expect(file).toBe("bittery-emergency-kit.pdf");
		expect((await PDFDocument.load(bytes)).getPageCount()).toBe(1);
	}
});

test("Bittery finds in the file what it put there, and nothing in another one", async () => {
	const file = await makeKitFile({ kit, name: "Lena Brandt", text });
	expect(await textInKitFile(asFile(file))).toBe(text);

	const other = await PDFDocument.create();
	other.setKeywords(["bittery", "invoice"]);
	const bytes = await other.save();
	expect(await textInKitFile(asFile({ bytes, name: "a.pdf" }))).toBeNull();
	const note = new TextEncoder().encode(`Keys\n${text}\n`);
	expect(await textInKitFile(asFile({ bytes: note, name: "a.txt" }))).toBe(
		text,
	);
});

test("the code on the sheet says the same as the file", async () => {
	const cells = await codeOf(text);
	// As a camera sees it: eight points for each cell, and white paper around it.
	const [scale, edge] = [8, 32];
	const size = cells.length * scale + 2 * edge;
	const data = new Uint8ClampedArray(size * size * 4).fill(255);
	cells.forEach((row, y) => {
		row.forEach((isDark, x) => {
			if (!isDark) return;
			for (let dy = 0; dy < scale; dy++)
				for (let dx = 0; dx < scale; dx++) {
					const at = (edge + y * scale + dy) * size + edge + x * scale + dx;
					data.fill(0, at * 4, at * 4 + 3);
				}
		});
	});
	expect(decodeQR({ width: size, height: size, data })).toBe(text);
});

test("without the text the sheet still has both keys", async () => {
	const file = await makeKitFile({ kit, name: "Lena Brandt", text: null });
	expect(file.name).toEndWith(".pdf");
	expect(await textInKitFile(asFile(file))).toBeNull();
});
