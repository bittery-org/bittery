import { expect, test } from "bun:test";
import { isWeakPassword, ratePassword } from "../password-analysis";
import ratings from "./password-ratings.json";

// Core reads the same list, so that a phone and the Web say the same about one password.
test("every password has its rating", () => {
	const rated = ratings.map(([password = ""]) => [
		password,
		ratePassword(password),
	]);
	expect<string[][]>(rated).toEqual(ratings);
});

test("a form and the page about security call the same ones weak", () => {
	expect(isWeakPassword("garten77")).toBe(true);
	expect(isWeakPassword("xK9!pQ2#vL")).toBe(false);
});
