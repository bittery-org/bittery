import {
	decodeRuntimeClientIdentity,
	serveWebRuntimeWorker,
	type WebRuntimeWorkerScope,
} from "@bittery/client-runtime/web/worker-entry";
import { loadRuntimeWasm } from "@bittery/crypto-wasm/runtime";

const authClient = decodeRuntimeClientIdentity(self.name);
if (authClient === undefined)
	throw new Error("The Runtime worker was started without a client identity.");

serveWebRuntimeWorker(globalThis as unknown as WebRuntimeWorkerScope, {
	loadWasm: loadRuntimeWasm,
	authClient,
});
