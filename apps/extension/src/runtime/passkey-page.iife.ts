/**
 * Runs in the page itself and stands before `navigator.credentials`. It holds no secret and decides
 * nothing: the page can read and change everything here. Whatever Bittery does not do goes to the
 * browser, with exactly what the website asked.
 */

import { base64UrlToBytes, bytesToBase64Url } from "../passkey/base64";
import {
	FROM_PAGE,
	type FromPage,
	type PasskeyOutcome,
	type PasskeyQuestion,
	TO_PAGE,
	type ToPage,
} from "./passkey-messages";

const ES256 = -7;
/** Without the other script nobody would ever answer. */
const SOMEBODY_LISTENS_MS = 1_000;

const text = (bytes: BufferSource) =>
	bytesToBase64Url(
		ArrayBuffer.isView(bytes)
			? new Uint8Array(bytes.buffer, bytes.byteOffset, bytes.byteLength)
			: new Uint8Array(bytes),
	);
const bytes = (value: string) =>
	new Uint8Array(base64UrlToBytes(value)).buffer as ArrayBuffer;
const ids = (list: PublicKeyCredentialDescriptor[] | undefined) =>
	(list ?? []).map(({ id }) => text(id));

function toUse(options?: CredentialRequestOptions): PasskeyQuestion | null {
	const asked = options?.publicKey;
	if (asked === undefined || isQuiet(options?.mediation)) return null;
	return {
		kind: "use",
		challenge: text(asked.challenge),
		rpId: asked.rpId ?? null,
		mustVerify: asked.userVerification === "required",
		allowed: ids(asked.allowCredentials),
	};
}

function toCreate(options?: CredentialCreationOptions): PasskeyQuestion | null {
	const asked = options?.publicKey;
	const { mediation } = Object(options) as CredentialRequestOptions;
	if (asked === undefined || isQuiet(mediation)) return null;
	const selection = asked.authenticatorSelection;
	const algorithms = asked.pubKeyCredParams;
	if (
		selection?.authenticatorAttachment === "cross-platform" ||
		(algorithms.length > 0 && !algorithms.some(({ alg }) => alg === ES256))
	)
		return null;
	return {
		kind: "create",
		challenge: text(asked.challenge),
		rpId: asked.rp.id ?? null,
		mustVerify: selection?.userVerification === "required",
		rpName: String(asked.rp.name),
		userId: text(asked.user.id),
		userName: String(asked.user.name),
		userDisplayName: String(asked.user.displayName),
		excluded: ids(asked.excludeCredentials),
	};
}

/** The website did not ask because somebody clicked. Only the browser offers something then. */
const isQuiet = (mediation: string | undefined) =>
	mediation === "conditional" || mediation === "silent";

function ask(
	question: PasskeyQuestion,
	signal: AbortSignal | undefined,
): Promise<PasskeyOutcome> {
	const id = crypto.randomUUID();
	const send = (question: PasskeyQuestion | null) =>
		window.postMessage({ source: FROM_PAGE, id, question } as FromPage);
	return new Promise((resolve, reject) => {
		const onAnswer = ({ source, data }: MessageEvent<ToPage | undefined>) => {
			if (source !== window || data?.source !== TO_PAGE || data.id !== id)
				return;
			clearTimeout(nobodyListens);
			if (data.outcome === null) return;
			done();
			resolve(data.outcome);
		};
		const onAbort = () => {
			done();
			send(null);
			reject(signal?.reason);
		};
		const nobodyListens = setTimeout(() => {
			done();
			resolve({ type: "browser" });
		}, SOMEBODY_LISTENS_MS);
		const done = () => {
			clearTimeout(nobodyListens);
			window.removeEventListener("message", onAnswer);
			signal?.removeEventListener("abort", onAbort);
		};
		window.addEventListener("message", onAnswer);
		signal?.addEventListener("abort", onAbort);
		send(question);
	});
}

/** The website expects the object of the browser, also with `instanceof`. */
function credential(
	id: string,
	response: object,
	json: Record<string, unknown>,
	extensions: object,
): PublicKeyCredential {
	const authenticatorAttachment = "platform";
	const type = "public-key";
	return Object.setPrototypeOf(
		{
			id,
			rawId: bytes(id),
			type,
			response,
			authenticatorAttachment,
			getClientExtensionResults: () => extensions,
			toJSON: () => ({
				id,
				rawId: id,
				type,
				response: json,
				authenticatorAttachment,
				clientExtensionResults: extensions,
			}),
		},
		PublicKeyCredential.prototype,
	);
}

function answer(
	outcome: Exclude<PasskeyOutcome, { type: "browser" }>,
	options: CredentialCreationOptions | undefined,
): PublicKeyCredential {
	switch (outcome.type) {
		case "used": {
			const { assertion } = outcome;
			const response = {
				clientDataJSON: bytes(assertion.clientDataJson),
				authenticatorData: bytes(assertion.authenticatorData),
				signature: bytes(assertion.signature),
				userHandle: bytes(assertion.userHandle),
			};
			Object.setPrototypeOf(response, AuthenticatorAssertionResponse.prototype);
			const {
				clientDataJson: clientDataJSON,
				credentialId,
				...rest
			} = assertion;
			return credential(
				credentialId,
				response,
				{ clientDataJSON, ...rest },
				{},
			);
		}
		case "created": {
			const { created } = outcome;
			const response = {
				clientDataJSON: bytes(created.clientDataJson),
				attestationObject: bytes(created.attestationObject),
				getAuthenticatorData: () => bytes(created.authenticatorData),
				getPublicKey: () => bytes(created.publicKey),
				getPublicKeyAlgorithm: () => ES256,
				getTransports: () => [...created.transports],
			};
			Object.setPrototypeOf(
				response,
				AuthenticatorAttestationResponse.prototype,
			);
			const { clientDataJson: clientDataJSON, credentialId, ...rest } = created;
			const json = { clientDataJSON, publicKeyAlgorithm: ES256, ...rest };
			const asksForKind = options?.publicKey?.extensions?.credProps === true;
			const extensions = asksForKind ? { credProps: { rk: true } } : {};
			return credential(credentialId, response, json, extensions);
		}
		case "exists":
			throw new DOMException(
				"This device has a passkey for this account already.",
				"InvalidStateError",
			);
		case "refused":
			throw new DOMException(
				"The operation either timed out or was not allowed.",
				"NotAllowedError",
			);
	}
}

function standBefore<Options extends { signal?: AbortSignal }>(
	native: (options?: Options) => Promise<Credential | null>,
	read: (options?: Options) => PasskeyQuestion | null,
) {
	return async (options?: Options): Promise<Credential | null> => {
		let question: PasskeyQuestion | null = null;
		try {
			if (!options?.signal?.aborted) question = read(options);
		} catch {
			// The browser says what is wrong with it.
		}
		if (question === null) return native(options);
		const outcome = await ask(question, options?.signal);
		return outcome.type === "browser"
			? native(options)
			: answer(outcome, options as CredentialCreationOptions);
	};
}

// Missing on a page without encryption.
const container = navigator.credentials;
if (container !== undefined && "PublicKeyCredential" in window) {
	const { create, get } = container;
	Object.defineProperties(container, {
		create: {
			configurable: true,
			writable: true,
			value: standBefore(create.bind(container), toCreate),
		},
		get: {
			configurable: true,
			writable: true,
			value: standBefore(get.bind(container), toUse),
		},
	});
}
