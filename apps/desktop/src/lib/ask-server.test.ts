import { expect, test } from "bun:test";
import { createApiClientForServer } from "@bittery/shared/api-client-factory";
import type { AskServerArgs } from "../generated/tauri-commands";
import { askServer } from "./ask-server";

const SECRET = "k7qm-x2pd-9rtw-h4vz-c3nb";

function client(url: string, answer: () => Promise<string>) {
	const asked: AskServerArgs[] = [];
	const fetch = askServer(
		`${url}/open#${SECRET}`,
		{ insecureTransportConfirmed: true },
		{
			askServer: async (args) => {
				asked.push(args);
				return {
					status: 200,
					contentType: "application/json",
					body: await answer(),
				};
			},
		},
	);
	return { asked, api: createApiClientForServer(url, undefined, { fetch }) };
}

test("a question names the Server and what is asked, also below a path", async () => {
	const { asked, api } = client("https://example.test/bittery", async () =>
		JSON.stringify({ allowPublicSignup: true }),
	);
	const { data } = await api.auth.registrationStatus();
	expect(data.allowPublicSignup).toBe(true);
	expect(asked).toEqual([
		{
			serverUrl: `https://example.test/bittery/open#${SECRET}`,
			asStranger: false,
			insecureTransportConfirmed: true,
			method: "GET",
			path: "/api/v1/auth/registration-status",
			body: null,
		},
	]);
});

test("what is written goes along, and silence is a failed request", async () => {
	const { asked, api } = client("https://example.test", async () => {
		throw "The Server could not be reached";
	});
	await expect(
		api.auth.checkEmail({ email: "lena@brandt.example" }),
	).rejects.toMatchObject({ name: "ApiTransportError" });
	expect(asked[0]?.body).toBe('{"email":"lena@brandt.example"}');
});
