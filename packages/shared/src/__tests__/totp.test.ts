import { describe, expect, test } from "bun:test";
import {
	base32Decode,
	generateTotpAt,
	isValidBase32,
	parseOtpAuthUri,
} from "../totp";

const text = (bytes: Uint8Array) => new TextDecoder().decode(bytes);

describe("a key in Base32", () => {
	test("is read in every spelling", () => {
		for (const key of [
			"JBSWY3DPEB3W64TMMQ======",
			"JBSWY3DPEB3W64TMMQ",
			"jbsw y3dp eb3w 64tm mq",
		]) {
			expect(isValidBase32(key)).toBe(true);
			expect(text(base32Decode(key))).toBe("Hello world");
		}
	});

	test("has only its own signs", () => {
		for (const key of ["invalid!@#", "01890"]) {
			expect(isValidBase32(key)).toBe(false);
			expect(() => base32Decode(key)).toThrow();
		}
		expect(isValidBase32("")).toBe(false);
	});
});

describe("a code", () => {
	// The examples of RFC 6238.
	const keys = {
		SHA1: "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ",
		SHA256: "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQGEZA",
		SHA512:
			"GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQGEZDGNA",
	} as const;
	for (const [algorithm, seconds, code] of [
		["SHA1", 59, "94287082"],
		["SHA1", 1111111109, "07081804"],
		["SHA1", 20000000000, "65353130"],
		["SHA256", 59, "46119246"],
		["SHA256", 1111111109, "68084774"],
		["SHA512", 59, "90693936"],
		["SHA512", 1111111109, "25091201"],
	] as const)
		test(`of ${algorithm} at ${seconds} is the one of the standard`, async () => {
			const secret = keys[algorithm];
			const options = { secret, algorithm, digits: 8 } as const;
			expect(await generateTotpAt(options, seconds)).toBe(code);
		});

	test("has six digits for thirty seconds if nothing else is said", async () => {
		const secret = keys.SHA1;
		expect(await generateTotpAt({ secret }, 30)).toBe("287082");
		expect(await generateTotpAt({ secret }, 59)).toBe("287082");
		expect(await generateTotpAt({ secret }, 60)).not.toBe("287082");
	});

	test("is refused for a damaged Item", async () => {
		const secret = keys.SHA1;
		for (const digits of [0, 5, 9, 6.5])
			await expect(
				generateTotpAt({ secret, digits: digits as 6 }, 59),
			).rejects.toThrow();
		for (const period of [0, -30, 1.5])
			await expect(generateTotpAt({ secret, period }, 59)).rejects.toThrow();
	});
});

test("a link for an authenticator is read for an import", () => {
	expect(
		parseOtpAuthUri(
			"otpauth://totp/Service:user@test.com?secret=ABCDEFGH&issuer=Service&algorithm=SHA256&digits=8&period=60",
		),
	).toMatchObject({
		type: "totp",
		secret: "ABCDEFGH",
		issuer: "Service",
		accountName: "user@test.com",
		algorithm: "SHA256",
		digits: 8,
		period: 60,
	});
	expect(() => parseOtpAuthUri("otpauth://totp/a?issuer=b")).toThrow();
	expect(() => parseOtpAuthUri("https://example.com/totp?secret=AB")).toThrow();
});
