// What the Client Runtime needs of the combined WASM, without the crypto bindings that Desktop and the
// Extension still call directly.
import init, {
	openSharedItem,
	WebClientRuntime,
} from "./generated/wasm-bindgen/index.js";

const wasm = new URL("./generated/wasm-bindgen/index_bg.wasm", import.meta.url);
let ready: Promise<unknown> | undefined;

/** Loads the WASM once. After a failure the next call tries again. */
export async function loadRuntimeWasm() {
	ready ??= init({ module_or_path: wasm }).catch((error: unknown) => {
		ready = undefined;
		throw error;
	});
	await ready;
	return { openSharedItem, WebClientRuntime };
}
