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
