import type { ApiFetch } from "@bittery/api-contract";
import { RuntimeRequestError } from "@bittery/client-runtime/client";
import * as native from "./native";

/**
 * How a page asks a Server something that needs no Account. The Server would not let it read an answer
 * itself, so the Tauri process asks, and knows which few questions there are.
 */
export function askServer(
	/** The whole address, or the short one of an Account whose secret Core knows. */
	address: string,
	{
		insecureTransportConfirmed,
		asStranger = false,
	}: { insecureTransportConfirmed: boolean; asStranger?: boolean },
	bridge: Pick<typeof native, "askServer"> = native,
): ApiFetch {
	return async (request) => {
		const url = new URL(request.url);
		// The Server can lie below a path of its own.
		const start = Math.max(url.pathname.lastIndexOf("/api/"), 0);
		const answer = await bridge
			.askServer({
				serverUrl: address,
				asStranger,
				insecureTransportConfirmed,
				method: request.method,
				path: url.pathname.slice(start) + url.search,
				body: request.method === "GET" ? null : await request.text(),
			})
			// What `fetch` throws when nobody answers.
			.catch((reason) => {
				if (reason === "SERVER_KEY_MISMATCH")
					throw new RuntimeRequestError(reason, "Server key changed");
				throw new TypeError(String(reason));
			});
		return new Response(answer.body || null, {
			status: answer.status,
			headers: { "content-type": answer.contentType },
		});
	};
}
