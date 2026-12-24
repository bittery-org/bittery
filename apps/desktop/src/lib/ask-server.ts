import type { ApiFetch } from "@bittery/api-contract";
import * as native from "./native";

/**
 * How a page asks a Server something that needs no Account. The Server would not let it read an answer
 * itself, so the Tauri process asks, and knows which few questions there are.
 */
export function askServer(
	insecureTransportConfirmed: boolean,
	bridge: Pick<typeof native, "askServer"> = native,
): ApiFetch {
	return async (request) => {
		const url = new URL(request.url);
		// The Server can lie below a path of its own.
		const start = url.pathname.lastIndexOf("/api/");
		const answer = await bridge
			.askServer({
				serverUrl: url.origin + url.pathname.slice(0, Math.max(start, 0)),
				insecureTransportConfirmed,
				method: request.method,
				path: url.pathname.slice(Math.max(start, 0)) + url.search,
				body: request.method === "GET" ? null : await request.text(),
			})
			// What `fetch` throws when nobody answers.
			.catch((reason) => {
				throw new TypeError(String(reason));
			});
		return new Response(answer.body || null, {
			status: answer.status,
			headers: { "content-type": answer.contentType },
		});
	};
}
