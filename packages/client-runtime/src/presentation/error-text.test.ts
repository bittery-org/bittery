import { afterEach, describe, expect, test } from "bun:test";
import { ApiError, ApiTransportError } from "@bittery/api-contract";
import { overwriteGetLocale } from "@bittery/i18n/paraglide/runtime";
import type { RuntimeErrorCode } from "../../generated/runtime-protocol/contract";
import schema from "../../generated/runtime-protocol/contract.schema.json";
import { RuntimeRequestError } from "../client";
import { errorText } from "./error-text";

const CODES = schema.$defs.RuntimeErrorCode.oneOf.flatMap((part) =>
	"enum" in part ? part.enum : [part.const],
) as RuntimeErrorCode[];
const SECRET = "vault_1 of server.example answered 0x00";

afterEach(() => overwriteGetLocale(() => "en"));

describe("what a person reads when something goes wrong", () => {
	for (const locale of ["en", "de"] as const)
		test(`every code has a plain text in ${locale}`, () => {
			overwriteGetLocale(() => locale);
			for (const code of CODES) {
				const text = errorText(new RuntimeRequestError(code, SECRET));
				// Two sentences at most, no code, nothing Core or the Server wrote.
				expect(text).toMatch(/^[A-ZÄÖÜ].{20,150}\.$/);
				expect(text).not.toMatch(/[A-Z]{2,}|_|Runtime|vault_1/);
			}
		});

	test("a refusal is only explained by the screen that knows the reason", () => {
		const refused = new RuntimeRequestError(
			"AUTHENTICATION_UNAVAILABLE",
			SECRET,
		);
		const offline = new RuntimeRequestError("CONNECTION_REQUIRED", SECRET);
		expect(errorText(refused, "Choose another picture.")).toBe(
			"Choose another picture.",
		);
		expect(errorText(offline, "Choose another picture.")).toBe(
			errorText(offline),
		);
	});

	test("an answer of the public API reads like one of the Runtime", () => {
		const problem = (status: number) =>
			new ApiError({ type: "t", title: "T", status, code: "C" }, null);
		const runtime = (code: RuntimeErrorCode) =>
			errorText(new RuntimeRequestError(code, ""));

		expect(errorText(new ApiTransportError(new TypeError("fetch")))).toBe(
			runtime("CONNECTION_REQUIRED"),
		);
		expect(errorText(problem(404))).toBe(runtime("AUTHORITY_MISSING"));
		expect(errorText(problem(503))).toBe(runtime("RETRYABLE_TRANSPORT"));
	});

	test("somebody who tried too often reads that waiting helps", () => {
		const answer = {
			code: "RATE_LIMITED",
			fieldErrors: [],
			message: SECRET,
			requestId: "r",
			retryAfterSeconds: 60,
			retryable: true,
			status: 429,
		} as const;
		const text = "You tried this too often. Wait a few minutes and try again.";
		expect(
			errorText(
				new RuntimeRequestError("RETRYABLE_TRANSPORT", SECRET, {
					...answer,
					fieldErrors: [],
				}),
			),
		).toBe(text);
		expect(
			errorText(
				new ApiError({ type: "t", title: "T", status: 429, code: "C" }, 60),
			),
		).toBe(text);
	});

	test("nothing an unknown error says is shown", () => {
		for (const error of [new Error(SECRET), SECRET, null, undefined])
			expect(errorText(error)).toBe(
				errorText(new RuntimeRequestError("INVARIANT_VIOLATION", "")),
			);
		expect(errorText(new DOMException(SECRET, "AbortError"))).toBe(
			errorText(new RuntimeRequestError("CANCELLED", "")),
		);
	});
});
