export type ApiFetch = (request: Request) => Promise<Response>;

export interface InsecureTransportPolicy {
	operatorEnabled: boolean;
	accountConfirmed: boolean;
}

export interface HttpServerUrlClassification {
	url: URL;
	isLoopback: boolean;
	isRemoteHttp: boolean;
	shouldInferHttp: boolean;
}

/**
 * A request that never reached the API: a name that does not resolve, a refused or
 * reset connection, a socket that timed out.
 *
 * There is no response and so no problem document to read, and `fetch` rejects with
 * an engine-specific string ("Failed to fetch" in Chromium, "Load failed" in WebKit)
 * that must never reach a user. The original rejection is kept as `cause`.
 */
export class ApiTransportError extends Error {
	// Declared rather than only assigned: the class adds no other member, so
	// without a literal `name` it is structurally an `Error` and a type predicate
	// cannot tell the two apart.
	readonly name = "ApiTransportError";

	constructor(cause: unknown) {
		super("The server could not be reached.", { cause });
	}
}

export function isApiTransportError(
	error: unknown,
): error is ApiTransportError {
	return error instanceof ApiTransportError;
}

/**
 * Turns a request that failed into an `ApiTransportError`.
 *
 * `fetch` rejects with a `TypeError` when a request does not complete, and with nothing else. So
 * whatever a caller's own fetch raises on purpose is left alone, and so is a cancelled request. The
 * name counts too, because a `TypeError` from another realm fails `instanceof`.
 */
export function reachingServer(fetch: ApiFetch): ApiFetch {
	return async (request) => {
		try {
			return await fetch(request);
		} catch (error) {
			const isFailedRequest =
				error instanceof TypeError ||
				(error as { name?: unknown } | null)?.name === "TypeError";
			if (!isFailedRequest || request.signal.aborted) throw error;
			throw new ApiTransportError(error);
		}
	};
}

function isLoopbackHostname(hostname: string): boolean {
	const normalized = hostname.toLowerCase();
	return (
		normalized === "localhost" ||
		normalized === "::1" ||
		normalized === "[::1]" ||
		/^127(?:\.\d{1,3}){3}$/.test(normalized)
	);
}

export function classifyHttpServerUrl(
	value: string,
): HttpServerUrlClassification {
	const url = new URL(value);
	if (url.protocol !== "http:" && url.protocol !== "https:") {
		throw new TypeError("Server URL must use HTTP or HTTPS.");
	}

	const isLoopback = isLoopbackHostname(url.hostname);
	return {
		url,
		isLoopback,
		isRemoteHttp: url.protocol === "http:" && !isLoopback,
		shouldInferHttp: isLoopback || url.hostname === "0.0.0.0",
	};
}
