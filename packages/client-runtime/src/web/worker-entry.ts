/**
 * The Web Worker composition root.
 */

import { IndexedDbReplicaExecutor } from "../indexeddb-executor";
import { WebAttachmentDownloadSinkExecutor } from "../web-attachment-download-sink";
import { WebAttachmentUploadSourceExecutor } from "../web-attachment-upload-source";
import { WebBinaryTransferExecutor } from "../web-binary-transfer-executor";
import { WebHttpTransportExecutor } from "../web-http-transport-executor";
import { WebStorage } from "../web-storage";
import { createWorkerHostRpc } from "../worker/host-rpc";
import { serveWorkerChannels, type WorkerRouterScope } from "../worker/router";
import {
	createRuntimeWorkerService,
	type RuntimeAuthClientConfig,
	type RuntimeWasm,
} from "../worker-runtime";

import { announceChanges, CLAIM_TAB } from "./tabs";

export { decodeRuntimeClientIdentity } from "./client-identity";

export interface WebRuntimeWorkerScope extends WorkerRouterScope {}

export interface WebRuntimeWorkerDeps {
	/** The combined WASM module. The host supplies it; only it may import the bindings. */
	loadWasm(): Promise<RuntimeWasm>;
	/** Who this client is on the Server. The host reads it; the Worker cannot. */
	authClient: RuntimeAuthClientConfig;
	/** Test-only substitution; production proves the actual Worker-global timer. */
	deviceTimerLivenessProbe?: () => Promise<void>;
}

/** Serves the Runtime. Nothing is loaded until a request arrives. */
export function serveWebRuntimeWorker(
	scope: WebRuntimeWorkerScope,
	deps: WebRuntimeWorkerDeps,
): void {
	const hostRpc = createWorkerHostRpc(scope);
	let tab: string | undefined;
	serveWorkerChannels(scope, {
		runtime: createRuntimeWorkerService({
			storage: new WebStorage(),
			executor: announceChanges(new IndexedDbReplicaExecutor(), () => tab),
			claimTab: async () => {
				tab = await hostRpc.request<string | undefined>(CLAIM_TAB);
				return tab;
			},
			platformStorageExecutor: {
				invoke: (requestJson) => hostRpc.request<string>(requestJson),
			},
			httpExecutor: new WebHttpTransportExecutor(),
			binaryTransferExecutorFactory: () => new WebBinaryTransferExecutor(),
			prepareAttachmentDownloadSinkRuntimeIncarnation: async (
				runtimeIncarnation,
			) => {
				await hostRpc.request<string>({
					type: "attachmentDownloadSinkRuntimeScope",
					runtimeIncarnation,
					phase: "prepare",
				});
			},
			commitAttachmentDownloadSinkRuntimeIncarnation: async (
				runtimeIncarnation,
			) => {
				await hostRpc.request<string>({
					type: "attachmentDownloadSinkRuntimeScope",
					runtimeIncarnation,
					phase: "commit",
				});
			},
			attachmentDownloadSinkExecutorFactory: (runtimeIncarnation) =>
				new WebAttachmentDownloadSinkExecutor(
					(payload) => hostRpc.request<string>(payload),
					runtimeIncarnation,
				),
			attachmentUploadSourceExecutorFactory: (runtimeIncarnation) =>
				new WebAttachmentUploadSourceExecutor(
					(payload) => hostRpc.request(payload),
					runtimeIncarnation,
				),
			...(deps.deviceTimerLivenessProbe === undefined
				? {}
				: { deviceTimerLivenessProbe: deps.deviceTimerLivenessProbe }),
			loadWasm: deps.loadWasm,
			authClient: deps.authClient,
		}),
	});
}
