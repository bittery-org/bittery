import { expect, test } from "bun:test";
import { isWeakPassword, ratePassword } from "../password-analysis";

test("a common word is weak, a long random one is not", () => {
	for (const password of ["password", "garten77", "zalando1"])
		expect(isWeakPassword(password)).toBe(true);
	expect(isWeakPassword("G00d-Rotation-Passphrase-4kQz")).toBe(false);
});

test("a password is only strong if it is long as well", () => {
	expect(ratePassword("sommer")).toBe("weak");
	expect(ratePassword("xK9!pQ2#vL")).toBe("fair");
	expect(ratePassword("xK9!pQ2#vL7$mR4%")).toBe("strong");
});
