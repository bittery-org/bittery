/**
 * Drives `src/lib/hostname.ts` against `src/lib/domain-matching.vectors.json`.
 */

import { describe, expect, test } from "bun:test";
import vectors from "../../src/lib/domain-matching.vectors.json";
import {
	hostnameMatches,
	normalizeHost,
	registrableDomain,
} from "../../src/lib/hostname";

describe("normalizeHost", () => {
	for (const { input, expected } of vectors.normalizeHost) {
		test(`${JSON.stringify(input)} -> ${JSON.stringify(expected)}`, () => {
			expect(normalizeHost(input)).toBe(expected);
		});
	}
});

describe("registrableDomain", () => {
	for (const { input, expected } of vectors.registrableDomain) {
		test(`${JSON.stringify(input)} -> ${JSON.stringify(expected)}`, () => {
			expect(registrableDomain(input)).toBe(expected);
		});
	}
});

describe("hostnameMatches", () => {
	for (const { left, right, expected } of vectors.matches) {
		test(`${JSON.stringify(left)} vs ${JSON.stringify(right)} -> ${expected}`, () => {
			expect(hostnameMatches(left, right)).toBe(expected);
			// Matching has to be symmetric, or "offer this credential here" would
			// depend on which side the caller happened to pass first.
			expect(hostnameMatches(right, left)).toBe(expected);
		});
	}
});

describe("hostnameMatches over a corpus", () => {
	/**
	 * Shapes that have broken matching before: public suffixes as hosts, sibling
	 * and deep subdomains, multi-label suffixes, and both spellings of an IDN.
	 */
	const CORPUS = [
		"example.com",
		"www.example.com",
		"login.example.com",
		"a.b.example.com",
		"other.com",
		"com",
		"co.uk",
		"bbc.co.uk",
		"www.bbc.co.uk",
		"news.bbc.co.uk",
		"itv.co.uk",
		"example.com.au",
		"shop.example.com.au",
		"com.au",
		"localhost",
		"192.168.0.1",
		"bücher.de",
		"xn--bcher-kva.de",
		"shop.bücher.de",
		"com.android.chrome",
	];

	test("hostnameMatches is symmetric over the whole corpus", () => {
		const asymmetric: string[] = [];
		for (const left of CORPUS) {
			for (const right of CORPUS) {
				if (hostnameMatches(left, right) !== hostnameMatches(right, left)) {
					asymmetric.push(`${left} / ${right}`);
				}
			}
		}
		expect(asymmetric).toEqual([]);
	});

	test("a public suffix is never the same site as a domain under it", () => {
		for (const [suffix, host] of [
			["com", "example.com"],
			["co.uk", "bbc.co.uk"],
			["com.au", "example.com.au"],
		]) {
			expect(hostnameMatches(suffix, host)).toBe(false);
			expect(hostnameMatches(host, suffix)).toBe(false);
		}
	});
});
