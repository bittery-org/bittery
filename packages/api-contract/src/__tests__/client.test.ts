import { describe, expect, test } from "bun:test";
import { type ApiClientOptions, createApiClient } from "../client.ts";
import { ApiError } from "../errors.ts";
import { ApiTransportError } from "../transport.ts";

/** A client whose Server gives the answer, and the requests that reach it. */
function asking(
	answer: () => Response | Promise<Response>,
	options: Partial<ApiClientOptions> = {},
) {
	const requests: Request[] = [];
	const client = createApiClient({
		serverUrl: "https://api.example.test/bittery/",
		authorizeInsecureTransport: async () => undefined,
		getClientMetadata: () => ({
			id: "client-123",
			platform: "extension",
			version: "0.5.1",
			language: "de",
		}),
		fetch: async (request) => {
			requests.push(request);
			return answer();
		},
		...options,
	});
	return { client, requests };
}

describe("the questions that need no Account", () => {
	test("a request says who asks and keeps its body and the path of the Server", async () => {
		const { client, requests } = asking(() =>
			Response.json({ secretKeyHint: "A1" }),
		);

		const { data } = await client.auth.checkEmail({
			email: "lena@example.test",
		});

		expect(data.secretKeyHint).toBe("A1");
		const [request] = requests;
		expect(`${request?.method} ${request?.url}`).toBe(
			"POST https://api.example.test/bittery/api/v1/auth/email-checks",
		);
		expect(await request?.json()).toEqual({ email: "lena@example.test" });
		const header = (name: string) => request?.headers.get(name);
		expect(header("Bittery-Client-Id")).toBe("client-123");
		expect(header("Bittery-Client-Platform")).toBe("extension");
		expect(header("Bittery-Client-Version")).toBe("0.5.1");
		expect(header("Accept-Language")).toBe("de");
		expect(header("Authorization")).toBeNull();
	});

	test("the secret of the door goes in a header and the answer is empty", async () => {
		const { client, requests } = asking(
			() => new Response(null, { status: 204 }),
		);
		expect(await client.door.open("secret")).toBeUndefined();
		expect(requests[0]?.headers.get("Bittery-Door")).toBe("secret");
		expect(requests[0]?.url).not.toContain("secret");
	});

	test("a refusal is an ApiError with the code of the Server", async () => {
		const { client } = asking(() =>
			Response.json(
				{
					type: "https://bittery.com/problems/not-found",
					title: "Not found",
					status: 404,
					code: "NOT_FOUND",
				},
				{ status: 404 },
			),
		);
		const failure = await client.share.public("token").catch((it) => it);
		expect(failure).toBeInstanceOf(ApiError);
		expect(failure.code).toBe("NOT_FOUND");
	});

	// "Failed to fetch" in Chromium and "Load failed" in WebKit must not reach a person.
	test("a Server that nobody reaches is an ApiTransportError", async () => {
		const { client } = asking(() => {
			throw new TypeError("Failed to fetch");
		});
		const failure = await client.meta.get().catch((it) => it);
		expect(failure).toBeInstanceOf(ApiTransportError);
		expect(failure.message).not.toContain("fetch");
		expect(failure.cause).toBeInstanceOf(TypeError);
	});

	test("what a caller's own fetch refuses, and a cancelled request, stay what they are", async () => {
		class Refused extends Error {}
		for (const reason of [
			new Refused("OPERATOR_DISABLED"),
			new DOMException("The operation was aborted.", "AbortError"),
		]) {
			const { client } = asking(() => {
				throw reason;
			});
			expect(await client.meta.get().catch((it) => it)).toBe(reason);
		}
	});

	test("plain HTTP to another computer needs both permissions, every time", async () => {
		const policy = { operatorEnabled: true, accountConfirmed: true };
		const { client, requests } = asking(() => Response.json({}), {
			serverUrl: "http://192.0.2.10:3000",
			authorizeInsecureTransport: async () => policy,
		});
		await client.auth.registrationStatus();
		for (const missing of ["operatorEnabled", "accountConfirmed"] as const) {
			policy[missing] = false;
			await expect(client.auth.registrationStatus()).rejects.toThrow(
				"Remote HTTP requires operator enablement and per-account confirmation.",
			);
			policy[missing] = true;
		}
		expect(requests).toHaveLength(1);
	});
});
