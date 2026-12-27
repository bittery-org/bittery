import { normalizeServerUrl } from "./server-url";

/**
 * The address of a Server as people pass it on: `https://bittery.example.com/open#<secret>`, and in an
 * Invitation its token behind that. The Server and Core read it in the same way, see ADR 0018.
 */
export interface ServerAddress {
	/** Where the Server is, without anything secret. */
	url: string;
	/** What opens it, or `null` if that part is missing or not whole. */
	secret: string | null;
	/** Something stands behind the `#`, whether it is whole or not. */
	hasSecondPart: boolean;
	invitationToken: string | null;
	/** Used only by native clients. Never send this in the door header. */
	pin?: string;
}

const PAGE = /\/open$/;
const SECRET = /^[2-9a-hjkmnp-z]{20}$/;

function readServerSecret(text: string): string | null {
	const signs = text.trim().replaceAll("-", "").toLowerCase();
	return SECRET.test(signs) ? (signs.match(/.{4}/g)?.join("-") ?? null) : null;
}

/** What stands behind the `#`, in the address bar as in a pasted address. */
export function readSecondPart(hash: string): Omit<ServerAddress, "url"> {
	const fragment = hash.replace(/^#/, "").trim();
	const pinned = /^([^/?]+)\?pin=([a-fA-F0-9]{64})$/.exec(fragment);
	const [secret = "", token] = pinned ? [pinned[1]] : fragment.split("/", 2);
	return {
		secret: readServerSecret(secret),
		hasSecondPart: secret !== "",
		invitationToken: token || null,
		...(pinned ? { pin: pinned[2]?.toLowerCase() } : {}),
	};
}

/** `null` when this is no address at all. */
export function readServerAddress(text: string): ServerAddress | null {
	const at = text.indexOf("#");
	const url = normalizeServerUrl(at < 0 ? text : text.slice(0, at), {
		operatorEnabled: true,
		accountConfirmed: true,
	});
	if (url === null) return null;
	const hash = at < 0 ? "" : text.slice(at);
	const part = readSecondPart(hash);
	// A damaged pairing code must never turn into an ordinary unpinned request.
	if (
		hash.includes("?") &&
		(!part.secret || !part.pin || !url.startsWith("https://"))
	)
		return null;
	return { url: url.replace(PAGE, ""), ...part };
}

export const wholeAddress = (
	url: string,
	secret: string | null,
	pin?: string,
): string =>
	secret === null ? url : `${url}/open#${secret}${pin ? `?pin=${pin}` : ""}`;
