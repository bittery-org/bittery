import { decodeOutcome } from "@bittery/client-runtime/client";
import type {
	RuntimeRequest,
	RuntimeResponse,
} from "@bittery/client-runtime/protocol";
import {
	createWebClientRuntime,
	encodeRuntimeClientIdentity,
} from "@bittery/client-runtime/web";
import { getServerUrl } from "../../src/lib/auth-server";
import type { TestUser } from "./auth";

const { runtime } = createWebClientRuntime({
	createWorker: () =>
		new Worker(new URL("../../src/lib/runtime.worker.ts", import.meta.url), {
			type: "module",
			name: encodeRuntimeClientIdentity({
				clientId: crypto.randomUUID(),
				platform: "web",
				version: "another-device",
			}),
		}),
});

export async function request(
	request: RuntimeRequest,
): Promise<RuntimeResponse> {
	const answer = await runtime.request(
		crypto.randomUUID(),
		JSON.stringify(request),
	);
	return decodeOutcome(answer.json);
}

export async function signIn(user: TestUser): Promise<string> {
	const answer = await request({
		type: "signIn",
		serverUrl: getServerUrl(),
		email: user.email,
		masterPassword: user.password,
		secretKey: user.secretKey,
		insecureTransportConfirmed: true,
	});
	if (answer.type !== "signedIn")
		throw new Error("The other Device could not sign in");
	return answer.accountId;
}
