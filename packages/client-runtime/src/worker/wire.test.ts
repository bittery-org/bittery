import { describe, expect, test } from "bun:test";
import { isWorkerReply, isWorkerRequest } from "./wire";

const workerRequests = [
	{ type: "request", channel: "runtime", id: 0, payload: { command: true } },
	{ type: "cancel", channel: "crypto", id: 1 },
	{ type: "close", id: 2 },
	{ type: "host-response", id: 3, ok: true, value: { answer: true } },
	{
		type: "host-response",
		id: 4,
		ok: false,
		code: "closed",
		message: "closed",
	},
] as const;

const workerReplies = [
	{ type: "host-request", id: 0, payload: { request: true } },
	{ type: "notification", channel: "runtime", value: { changed: true } },
	{
		type: "response",
		channel: "crypto",
		id: 1,
		ok: true,
		value: { answer: true },
	},
	{
		type: "response",
		channel: "runtime",
		id: 2,
		ok: false,
		code: "invalid-input",
		message: "invalid",
	},
	{ type: "close-ack", id: 3, ok: true },
	{
		type: "close-ack",
		id: 4,
		ok: false,
		code: "backend-failure",
		message: "failed",
	},
] as const;

function malformedShapes(valid: Record<string, unknown>): unknown[] {
	const accessor = { ...valid };
	Object.defineProperty(accessor, "type", {
		get: () => valid.type,
		enumerable: true,
	});
	const nonEnumerable = { ...valid };
	Object.defineProperty(nonEnumerable, "type", {
		value: valid.type,
		enumerable: false,
	});
	return [{ ...valid, extra: true }, accessor, nonEnumerable];
}

describe("worker wire envelopes", () => {
	test("accepts every exact WorkerRequest variant after structured clone", () => {
		for (const request of workerRequests) {
			expect(isWorkerRequest(structuredClone(request))).toBe(true);
		}
	});

	test("rejects extra, accessor, and non-enumerable WorkerRequest fields", () => {
		for (const request of workerRequests) {
			for (const malformed of malformedShapes({ ...request })) {
				expect(isWorkerRequest(malformed)).toBe(false);
			}
		}
	});

	test("accepts every exact WorkerReply variant after structured clone", () => {
		for (const reply of workerReplies) {
			expect(isWorkerReply(structuredClone(reply))).toBe(true);
		}
	});

	test("rejects extra, accessor, and non-enumerable WorkerReply fields", () => {
		for (const reply of workerReplies) {
			for (const malformed of malformedShapes({ ...reply })) {
				expect(isWorkerReply(malformed)).toBe(false);
			}
		}
	});
});
