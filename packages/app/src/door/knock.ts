import type { Knocked } from "../platform";

/** Every client asks this before a sign-in, so a stranger would ask it too. */
const QUESTION = "/api/v1/auth/registration-status";

/**
 * Asks the Server without the secret part of its address. Only the answer of the lock itself means
 * "closed": a proxy, a captive portal and silence say nothing about it.
 */
export async function knockAt(
	serverUrl: string,
	/** Must send neither the secret nor the cookie. */
	askLikeAStranger: (request: Request) => Promise<Response>,
): Promise<Knocked> {
	try {
		const answer = await askLikeAStranger(new Request(serverUrl + QUESTION));
		const said: unknown = await answer.json();
		if (typeof said !== "object" || said === null) return "unclear";
		if (answer.status === 403 && "code" in said)
			return said.code === "SERVER_CLOSED" ? "closed" : "unclear";
		return answer.ok && "allowPublicSignup" in said ? "open" : "unclear";
	} catch {
		return "unclear";
	}
}
