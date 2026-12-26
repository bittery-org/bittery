import { afterEach, describe, expect, setSystemTime, test } from "bun:test";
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
				// Two sentences at most, no code, nothing Core or the Server wrote. MB is a unit.
				expect(text).toMatch(/^[A-ZÄÖÜ].{20,150}\.$/);
				expect(text).not.toMatch(/(?!MB\b)[A-Z]{2,}|_|Runtime|vault_1/);
			}
		});

	test("whoever has no room for a file reads how much there is", () => {
		const full = (limitMegabytes?: number) =>
			errorText(
				new RuntimeRequestError("FILE_LIMIT_REACHED", SECRET, {
					status: 409,
					code: "FILE_LIMIT_REACHED",
					message: SECRET,
					requestId: "",
					retryable: false,
					retryAfterSeconds: null,
					limitMegabytes,
				}),
			);
		expect(full(5120)).toContain("5 GB together");
		expect(full(1536)).toContain("1.5 GB");
		expect(full(500)).toContain("500 MB");
		expect(full()).toContain("no room left");
		overwriteGetLocale(() => "de");
		expect(full(1536)).toContain("höchstens 1,5 GB");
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

	test("somebody who tried too often reads when it works again", () => {
		const problem = (retryAfterSeconds: number | null) => ({
			code: "RATE_LIMITED" as const,
			message: SECRET,
			requestId: "r",
			retryAfterSeconds,
			retryable: true,
			status: 429,
		});
		const core = (seconds: number | null) =>
			errorText(
				new RuntimeRequestError("RATE_LIMITED", SECRET, problem(seconds)),
			);
		const page = (seconds: number | null) =>
			errorText(
				new ApiError(
					{ type: "t", title: "T", status: 429, code: "RATE_LIMITED" },
					seconds,
				),
			);
		setSystemTime(new Date(2026, 11, 24, 21, 30, 5));
		overwriteGetLocale(() => "de");
		for (const text of [core, page]) {
			expect(text(90)).toBe(
				"Das war zu oft. Ab 21:32 kannst du es wieder versuchen.",
			);
			expect(text(86_400)).toMatch(
				/Ab Freitag.* 21:31 kannst du es wieder versuchen\.$/,
			);
			expect(text(null)).toBe(
				"Du hast das zu oft versucht. Versuch es später noch einmal.",
			);
		}
		overwriteGetLocale(() => "en");
		setSystemTime();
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
