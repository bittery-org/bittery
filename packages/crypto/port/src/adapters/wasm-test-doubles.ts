/**
 * An in-process double for the one thing this adapter loads: `@bittery/crypto-wasm`.
 * `createWasmCryptoPort` calls the backend directly, so the only seam is
 * `WasmCryptoPortDeps.loadBackend`.
 *
 * Nothing here is exported to production code.
 */

import type { KeyHandleLike } from "@bittery/crypto-wasm";
import type { KeyRef } from "../crypto-port";
import { createInMemoryCryptoPort } from "../testing/in-memory-crypto";
import type { UniffiBackend } from "../uniffi-bindings";
import type { WasmCryptoPortDeps } from "./wasm";

class KeyHandleDouble implements KeyHandleLike {
	constructor(readonly ref: KeyRef) {}

	async destroy(): Promise<void> {}
}

export type CryptoWasmDouble = UniffiBackend<KeyHandleLike> & {
	readonly liveHandleCount: number;
	readonly destroyCalls: number;
	nextUuidFailure: unknown;
};

function createCryptoWasmDouble(): CryptoWasmDouble {
	const port = createInMemoryCryptoPort();
	const live = new Set<KeyHandleDouble>();
	let nextUuidFailure: unknown = null;
	let destroyCalls = 0;

	function toPort(value: unknown): unknown {
		if (value instanceof KeyHandleDouble) {
			return value.ref;
		}
		if (value instanceof Uint8Array) {
			return value;
		}
		if (Array.isArray(value)) {
			return value.map(toPort);
		}
		if (typeof value === "object" && value !== null) {
			return Object.fromEntries(
				Object.entries(value).map(([key, member]) => [key, toPort(member)]),
			);
		}
		return value;
	}

	function fromPort(value: unknown): unknown {
		if (value instanceof Uint8Array) {
			return value;
		}
		if (Array.isArray(value)) {
			return value.map(fromPort);
		}
		if (typeof value !== "object" || value === null) {
			return value;
		}
		if (Object.getPrototypeOf(value) !== Object.prototype) {
			const handle = new KeyHandleDouble(value as KeyRef);
			live.add(handle);
			return handle;
		}
		return Object.fromEntries(
			Object.entries(value).map(([key, member]) => [key, fromPort(member)]),
		);
	}

	return new Proxy({} as CryptoWasmDouble, {
		get(_target, property) {
			if (property === "liveHandleCount") {
				return live.size;
			}
			if (property === "nextUuidFailure") {
				return nextUuidFailure;
			}
			if (property === "destroyCalls") {
				return destroyCalls;
			}
			if (property === "then") {
				return undefined;
			}
			return async (...args: readonly unknown[]) => {
				if (property === "generateUuid" && nextUuidFailure !== null) {
					const failure = nextUuidFailure;
					nextUuidFailure = null;
					throw failure;
				}
				const member = port[property as keyof typeof port] as unknown as (
					...values: readonly unknown[]
				) => Promise<unknown>;
				const value = await member.apply(port, args.map(toPort));
				if (property === "destroyKey") {
					destroyCalls += 1;
					live.delete(args[0] as KeyHandleDouble);
				}
				return fromPort(value);
			};
		},
		set(_target, property, value) {
			if (property !== "nextUuidFailure") {
				return false;
			}
			nextUuidFailure = value;
			return true;
		},
	});
}

export interface WasmDoublesOptions {
	/** Simulate a WASM module that will not instantiate. */
	wasmFailure?: unknown;
}

export interface WasmDoubles {
	/** Pass this to `createWasmCryptoPort`. */
	deps: WasmCryptoPortDeps;
	wasm: CryptoWasmDouble;
	/** How many times the backend loaded the WASM module. Should never exceed one. */
	readonly wasmLoads: number;
}

/** A fresh, empty double plus the `WasmCryptoPortDeps` that hand it out. */
export function createWasmDoubles(
	options: WasmDoublesOptions = {},
): WasmDoubles {
	const wasm = createCryptoWasmDouble();
	let wasmLoads = 0;

	return {
		deps: {
			loadBackend: async () => {
				wasmLoads += 1;
				if (options.wasmFailure !== undefined) {
					throw options.wasmFailure;
				}
				return wasm;
			},
		},
		wasm,
		get wasmLoads() {
			return wasmLoads;
		},
	};
}
