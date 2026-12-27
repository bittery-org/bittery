import { expect, test } from "bun:test";
import { readServerAddress, wholeAddress } from "./server-address";

const SECRET = "k7qm-x2pd-9rtw-h4vz-c3nb";
const URL = "https://bittery.example.com";

test("a whole address falls apart and comes together again", () => {
	for (const text of [
		`${URL}/open#${SECRET}`,
		` bittery.example.com/open#${SECRET.replaceAll("-", "").toUpperCase()} `,
		`${URL}/#${SECRET}`,
	]) {
		const address = readServerAddress(text);
		expect(address).toEqual({
			url: URL,
			secret: SECRET,
			hasSecondPart: true,
			invitationToken: null,
		});
		expect(wholeAddress(URL, address?.secret ?? null)).toBe(
			`${URL}/open#${SECRET}`,
		);
	}
	expect(
		readServerAddress(`${URL}/open#${SECRET}/token-1`)?.invitationToken,
	).toBe("token-1");
	expect(readServerAddress(`${URL}/bittery/open#${SECRET}`)?.url).toBe(
		`${URL}/bittery`,
	);
});

test("a link that was cut off says which part is missing", () => {
	const missing = readServerAddress(`${URL}/open`);
	expect([missing?.url, missing?.secret, missing?.hasSecondPart]).toEqual([
		URL,
		null,
		false,
	]);
	for (const short of ["k7qm-x2pd", `${SECRET}b`, SECRET.replace("k", "l")]) {
		const address = readServerAddress(`${URL}/open#${short}`);
		expect([address?.secret, address?.hasSecondPart]).toEqual([null, true]);
	}
	expect(readServerAddress("not an address")).toBeNull();
	expect(readServerAddress("ftp://bittery.example.com")).toBeNull();
});

test("the pairing key stays in the fragment and separate from the door header", () => {
	const pin = "ab".repeat(32);
	const link = `${URL}/open#${SECRET}?pin=${pin}`;
	const parsed = readServerAddress(link);
	expect(parsed?.secret).toBe(SECRET);
	expect(parsed?.pin).toBe(pin);
	expect(parsed?.invitationToken).toBeNull();
	expect(wholeAddress(URL, parsed?.secret ?? null, parsed?.pin)).toBe(link);
	for (const bad of [
		link.slice(0, -1),
		`${link}/token`,
		`${link}&pin=${pin}`,
		link.replace("https:", "http:"),
	]) {
		expect(readServerAddress(bad)).toBeNull();
	}
});
