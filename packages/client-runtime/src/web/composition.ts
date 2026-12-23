import type { WebVaultCapabilityScope } from "../web-vault-capability-scopes";
/**
 * The Web main-thread composition root: one Worker, one owner, every channel.
 *
 * A second owner would mean a second Worker and therefore a second Crypto key table, and a
 * `KeyRef` minted by one table is rejected by the other. The host keeps exactly one of these
 * at module scope, above React, and hands out this owner's channels.
 *
 * Nothing here starts the Worker. `createSharedWorkerOwner` spawns it on the first request,
 * which is what lets the Web build prerender its HTML without a Worker global.
 */

import {
	isAttachmentDownloadSinkCleanupHostRequest,
	isAttachmentDownloadSinkHostRequest,
	isAttachmentDownloadSinkRuntimeScopeRequest,
	WebAttachmentDownloadSinkRegistry,
} from "../web-attachment-download-sink";
import {
	isAttachmentUploadSourceHostRequest,
	WebAttachmentUploadSourceRegistry,
} from "../web-attachment-upload-source";

export type {
	AtomicAttachmentDownloadSink,
	AttachmentDownloadSinkGrant,
} from "../web-attachment-download-sink";

import type { AttachmentDownloadSinkGrant } from "../web-attachment-download-sink";

export type {
	AtomicAttachmentUploadSource,
	AttachmentUploadSourceGrant,
} from "../web-attachment-upload-source";

import type { AttachmentUploadSourceGrant } from "../web-attachment-upload-source";

import { WebPlatformStorageHost } from "../web-platform-storage-host";
import {
	createSharedWorkerOwner,
	type SharedWorkerHandle,
	type SharedWorkerOwner,
	type WorkerRpcChannel,
} from "../worker/owner";
import { createWorkerRuntime, type WorkerRuntime } from "../worker-runtime";
import { createAttachmentRuntimeIncarnationTransitions } from "./attachment-runtime-incarnation";
import { CLAIM_TAB, claimTab, onChangeInAnotherTab } from "./tabs";

export {
	decodeRuntimeClientIdentity,
	encodeRuntimeClientIdentity,
} from "./client-identity";

export interface WebClientRuntimeDeps {
	/**
	 * Spawns the Worker. The host passes a factory rather than a URL because a bundler only
	 * recognises a Worker entry when `new URL("./entry.ts", import.meta.url)` appears
	 * literally inside `new Worker(...)`; behind a variable it emits no chunk and the URL
	 * resolves to nothing. The literal therefore stays in the host module that owns the
	 * entry, and a test passes an in-process double through the same seam.
	 */
	createWorker: () => SharedWorkerHandle;
	/** Overrides the platform-storage reverse RPC. Tests use it; production does not. */
	handleHostRequest?: (
		payload: unknown,
		signal: AbortSignal,
	) => Promise<unknown>;
}

export interface WebClientRuntime {
	runtime: WorkerRuntime;
	/** Shared Rust identity normalization, executed by the existing Runtime Worker WASM. */
	normalizeAccountEmail(value: string): Promise<string>;
	/** The Crypto channel. The host wraps it in a `CryptoPort`; ticket 22 removes it. */
	cryptoChannel: WorkerRpcChannel;
	attachmentDownloadSinks: AttachmentDownloadSinkGrants;
	/**
	 * The only Upload-source authority a JavaScript host receives. Runtime-incarnation,
	 * reverse-RPC, retirement, and cleanup remain private to this composition root.
	 */
	attachmentUploadSources: AttachmentUploadSourceGrants;
	workerOwner: SharedWorkerOwner;
	/** Calls back when another tab stored something. `recheckDevice` then decides what it means. */
	onChangeInAnotherTab(listener: () => void): () => void;
	close(): Promise<void>;
}

/** A reusable JavaScript-host facade for granting one plaintext Upload source. */
export interface AttachmentUploadSourceGrants {
	captureScope(accountId: string, vaultId: string): WebVaultCapabilityScope;
	release(capabilityId: string): Promise<void>;
	grant(source: AttachmentUploadSourceGrant): string;
}

/** A reusable JavaScript-host facade for granting one atomic plaintext Download sink. */
export interface AttachmentDownloadSinkGrants {
	captureScope(accountId: string, vaultId: string): WebVaultCapabilityScope;
	release(capabilityId: string): Promise<void>;
	grant(sink: AttachmentDownloadSinkGrant): string;
}

export function createWebClientRuntime(
	deps: WebClientRuntimeDeps,
): WebClientRuntime {
	const platformStorage = new WebPlatformStorageHost();
	const attachmentDownloads = new WebAttachmentDownloadSinkRegistry();
	const attachmentDownloadSinks: AttachmentDownloadSinkGrants = {
		captureScope: (accountId, vaultId) =>
			attachmentDownloads.captureScope(accountId, vaultId),
		release: (id) => attachmentDownloads.release(id),
		grant: (sink) => attachmentDownloads.grant(sink),
	};
	const attachmentUploads = new WebAttachmentUploadSourceRegistry();
	const attachmentUploadSources: AttachmentUploadSourceGrants = {
		captureScope: (accountId, vaultId) =>
			attachmentUploads.captureScope(accountId, vaultId),
		release: (id) => attachmentUploads.release(id),
		grant: (source) => attachmentUploads.grant(source),
	};
	const fallbackHostRequest =
		deps.handleHostRequest ?? platformStorage.invoke.bind(platformStorage);
	const transitionAttachmentRuntimeIncarnation =
		createAttachmentRuntimeIncarnationTransitions(
			attachmentDownloads,
			attachmentUploads,
		);
	// A new Worker of the same page is still the same tab.
	let claiming: Promise<string | undefined> | undefined;
	let tab: string | undefined;
	const workerOwner = createSharedWorkerOwner({
		createWorker: deps.createWorker,
		handleHostRequest: (payload, signal) => {
			if ((payload as { type?: unknown } | null)?.type === CLAIM_TAB.type) {
				claiming ??= claimTab().then((claimed) => {
					tab = claimed;
					return claimed;
				});
				return claiming;
			}
			if (isAttachmentDownloadSinkRuntimeScopeRequest(payload)) {
				return transitionAttachmentRuntimeIncarnation(
					payload.phase,
					payload.runtimeIncarnation,
				);
			}
			if (isAttachmentUploadSourceHostRequest(payload)) {
				if (signal.aborted)
					return Promise.reject(new Error("Source request cancelled"));
				return attachmentUploads.invoke(
					payload.controlRequestJson,
					payload.runtimeIncarnation,
				);
			}
			if (isAttachmentDownloadSinkHostRequest(payload)) {
				if (signal.aborted)
					return Promise.reject(new Error("Sink request cancelled"));
				return attachmentDownloads.invoke(
					payload.controlRequestJson,
					payload.binaryChunk,
					payload.runtimeIncarnation,
				);
			}
			return fallbackHostRequest(payload, signal);
		},
		handleClosingHostRequest: (payload, signal) => {
			if (isAttachmentDownloadSinkRuntimeScopeRequest(payload)) {
				return transitionAttachmentRuntimeIncarnation(
					payload.phase,
					payload.runtimeIncarnation,
				);
			}
			if (isAttachmentUploadSourceHostRequest(payload) && !signal.aborted)
				return attachmentUploads.invoke(
					payload.controlRequestJson,
					payload.runtimeIncarnation,
				);
			if (
				!isAttachmentDownloadSinkCleanupHostRequest(payload) ||
				signal.aborted
			)
				return Promise.reject(new Error("Host request is fenced by close"));
			return attachmentDownloads.invoke(
				payload.controlRequestJson,
				undefined,
				payload.runtimeIncarnation,
			);
		},
		beforeWorkerTerminate: () =>
			Promise.all([
				attachmentDownloads.drainClose(),
				attachmentUploads.drainClose(),
			]).then(() => undefined),
		preserveHostRequestDuringClose: (payload) =>
			isAttachmentDownloadSinkHostRequest(payload) ||
			isAttachmentDownloadSinkRuntimeScopeRequest(payload) ||
			isAttachmentUploadSourceHostRequest(payload),
	});
	let closeTask: Promise<void> | undefined;
	const close = (): Promise<void> => {
		attachmentDownloads.beginClose();
		attachmentUploads.beginClose();
		if (closeTask !== undefined) return closeTask;
		const closing = workerOwner.close().then(
			() =>
				Promise.all([
					attachmentDownloads.drainClose(),
					attachmentUploads.drainClose(),
				]).then(() => undefined),
			async (error) => {
				await attachmentDownloads.drainClose();
				await attachmentUploads.drainClose();
				throw error;
			},
		);
		closeTask = closing;
		void closing.catch(() => {
			if (closeTask === closing) closeTask = undefined;
		});
		return closing;
	};
	const runtime = createWorkerRuntime(workerOwner.channel("runtime"), close);
	return {
		workerOwner,
		attachmentDownloadSinks,
		attachmentUploadSources,
		cryptoChannel: workerOwner.channel("crypto"),
		runtime,
		normalizeAccountEmail: runtime.normalizeAccountEmail,
		onChangeInAnotherTab: (listener) =>
			onChangeInAnotherTab(() => tab, listener),
		close: runtime.close,
	};
}
