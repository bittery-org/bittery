import { expect, test } from "bun:test";
import { PDFDocument } from "pdf-lib";
import { makeKitFile } from "./kit-file";

const keys = {
	secretKey: "A3-7QKM2P-2XHT4D-R6WVB-3NYCF-7JGLZ",
	recoveryKey: "R1-4TNQ2K-X2VDMH-7PWGC-L2RZF-3BYKJ-6HSTV-Q7MXD",
};
const serverUrl = "https://bittery.brandt.example";
const make = (owner: string[]) => makeKitFile({ keys, owner, serverUrl });

test("the kit is one page of a PDF, whatever letters a name has", async () => {
	for (const name of ["Lena Brandt", "Łukasz Żak", "山田 花子"]) {
		const { bytes, name: file } = await make([name, "lena@brandt.example"]);
		expect(file).toBe("bittery-emergency-kit.pdf");
		const kit = await PDFDocument.load(bytes);
		expect(kit.getPageCount()).toBe(1);
	}
});

test("a kit can hold only the key that is new", async () => {
	const { bytes, name } = await makeKitFile({
		keys: { recoveryKey: keys.recoveryKey },
		owner: ["Lena Brandt"],
		serverUrl,
	});
	expect(name).toEndWith(".pdf");
	expect(bytes.length).toBeLessThan((await make(["Lena Brandt"])).bytes.length);
});
