// Gives the WASM bindings in a folder the same names, wherever somebody builds them. CI compares the ones in Git.
// Names of exports carry the hash of a crate, which depends on the system of the computer, and comments a number.
import { readFileSync, writeFileSync } from "node:fs";
import path from "node:path";

const EXPORTS = 7;
const folder = process.argv[2];
const plain = (text) =>
	text.replace(/(wasm_bindgen|js_sys)_[0-9a-f]{8,16}(?=___)/g, "$1");

for (const name of ["index.js", "index.d.ts", "index_bg.wasm.d.ts"]) {
	const file = path.join(folder, name);
	const text = plain(readFileSync(file, "utf8"));
	writeFileSync(file, text.replace(/shim_idx: \d+/g, "shim_idx: _"));
}

/** Numbers in WASM are LEB128: seven bits in each byte, the lowest first, and all but the last one above 127. */
function numberAt(bytes, start) {
	let value = 0;
	let end = start;
	do value += (bytes[end] & 127) * 2 ** (7 * (end - start));
	while (bytes[end++] > 127);
	return [value, end];
}
const written = (value) =>
	value < 128
		? Buffer.from([value])
		: Buffer.concat([
				Buffer.from([(value % 128) + 128]),
				written(Math.floor(value / 128)),
			]);

/** How many there are, and then for each its name, its kind in one byte and its number. */
function renamed(section) {
	let [count, at] = numberAt(section, 0);
	const parts = [written(count)];
	for (; count > 0; count--) {
		const [length, start] = numberAt(section, at);
		const name = Buffer.from(
			plain(section.toString("utf8", start, start + length)),
		);
		[, at] = numberAt(section, start + length + 1);
		const rest = section.subarray(start + length, at);
		parts.push(written(name.length), name, rest);
	}
	return Buffer.concat(parts);
}

const file = path.join(folder, "index_bg.wasm");
const wasm = readFileSync(file);
const parts = [wasm.subarray(0, 8)];
for (let at = 8; at < wasm.length; ) {
	const id = wasm[at];
	const [length, start] = numberAt(wasm, at + 1);
	at = start + length;
	const section = wasm.subarray(start, at);
	const now = id === EXPORTS ? renamed(section) : section;
	parts.push(Buffer.from([id]), written(now.length), now);
}
writeFileSync(file, Buffer.concat(parts));
