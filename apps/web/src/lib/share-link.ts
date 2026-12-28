import { type ApiClient, createApiClient } from "@bittery/api-contract";
import { getLocale } from "@bittery/i18n/paraglide/runtime";
import { resolveInsecureTransportPolicy } from "@bittery/shared/server-transport-policy";
import type { SharedItemPayload } from "@bittery/shared/types";
import { getServerUrl } from "./auth-server";

/** The private app exchanges the secret for a same-origin cookie at /open. */
export function webApi(): ApiClient {
	return pageApi("same-origin");
}

/** A recipient never needs a door cookie, even on the private Web address. */
export function shareLinkApi(): ApiClient {
	return pageApi("omit");
}

function pageApi(credentials: RequestCredentials): ApiClient {
	// On remote HTTP the browser withholds randomUUID and the transport refuses the request.
	const id = crypto.randomUUID?.() ?? "";
	const serverUrl = getServerUrl();
	return createApiClient({
		serverUrl,

		fetch: (request) =>
			globalThis.fetch(request, { credentials, redirect: "error" }),
		// Nobody can confirm plain HTTP to another computer here, so a request fails and the page says so.
		authorizeInsecureTransport: () =>
			resolveInsecureTransportPolicy({ serverUrl, accountConfirmed: false }),
		getClientMetadata: () => ({
			id,
			platform: "web",
			version: import.meta.env.VITE_APP_VERSION ?? "0.0.0",
			// The email with the code speaks like this page.
			language: getLocale(),
		}),
	});
}

/**
 * The key stands behind the `#`, which the browser never sends to a Server: 32 bytes in Base64. If a chat
 * has cut off its end, it is no key, and nobody uses up the link with it.
 */
export function readShareKey(url: string): string | null {
	const key = new URL(url).hash.slice(1);
	return /^[A-Za-z0-9+/]{43}=$/.test(key) ? key : null;
}

interface SealedItem {
	encryptedItemData: string;
	encryptionIv: string;
}

/** Loads what opens a shared Item. Core reads the format that Core writes. */
export async function loadShareOpener() {
	const { loadRuntimeWasm } = await import("@bittery/crypto-wasm/runtime");
	const { openSharedItem } = await loadRuntimeWasm();
	return (shareKey: string, sealed: SealedItem): SharedItemPayload => {
		const item = openSharedItem(
			shareKey,
			sealed.encryptedItemData,
			sealed.encryptionIv,
		);
		if (item === undefined) throw new Error("The share link does not open");
		return JSON.parse(item) as SharedItemPayload;
	};
}
