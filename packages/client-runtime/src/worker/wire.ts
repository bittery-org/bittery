export const WORKER_CHANNELS = ["crypto", "runtime"] as const;

export type WorkerChannelName = (typeof WORKER_CHANNELS)[number];

export type WorkerRequest =
	| {
			type: "request";
			channel: WorkerChannelName;
			id: number;
			payload: unknown;
	  }
	| { type: "cancel"; channel: WorkerChannelName; id: number }
	| { type: "close"; id: number }
	| {
			type: "host-response";
			id: number;
			ok: true;
			value: unknown;
	  }
	| {
			type: "host-response";
			id: number;
			ok: false;
			code: string;
			message: string;
	  };

export type WorkerReply =
	| { type: "host-request"; id: number; payload: unknown }
	| {
			type: "notification";
			channel: WorkerChannelName;
			value: unknown;
	  }
	| {
			type: "response";
			channel: WorkerChannelName;
			id: number;
			ok: true;
			value: unknown;
	  }
	| {
			type: "response";
			channel: WorkerChannelName;
			id: number;
			ok: false;
			code: string;
			message: string;
	  }
	| { type: "close-ack"; id: number; ok: true }
	| { type: "close-ack"; id: number; ok: false; code: string; message: string };

export class WorkerRpcError extends Error {
	constructor(
		readonly code: string,
		message: string,
	) {
		super(message);
		this.name = "WorkerRpcError";
	}
}

function exactOwnDataFields(
	value: Record<string, unknown>,
	expected: string[],
): boolean {
	const keys = Reflect.ownKeys(value);
	if (
		keys.length !== expected.length ||
		keys.some((key) => typeof key !== "string") ||
		keys.map(String).sort().join("\0") !== expected.slice().sort().join("\0")
	)
		return false;
	return keys.every((key) => {
		const descriptor = Object.getOwnPropertyDescriptor(value, key);
		return (
			descriptor?.enumerable === true &&
			descriptor.get === undefined &&
			descriptor.set === undefined
		);
	});
}

function ownDataValue(value: Record<string, unknown>, key: string): unknown {
	const descriptor = Object.getOwnPropertyDescriptor(value, key);
	return descriptor?.get === undefined && descriptor?.set === undefined
		? descriptor?.value
		: undefined;
}

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === "object" && value !== null;
}

function isRequestId(value: unknown): value is number {
	return typeof value === "number" && Number.isSafeInteger(value) && value >= 0;
}

export function isWorkerChannelName(
	value: unknown,
): value is WorkerChannelName {
	return WORKER_CHANNELS.some((channel) => channel === value);
}

export function isWorkerRequest(value: unknown): value is WorkerRequest {
	if (!isRecord(value)) return false;
	try {
		const type = ownDataValue(value, "type");
		if (type === "close") {
			return exactOwnDataFields(value, ["type", "id"]) && isRequestId(value.id);
		}
		if (type === "host-response") {
			const ok = ownDataValue(value, "ok");
			if (ok === true) {
				return (
					exactOwnDataFields(value, ["type", "id", "ok", "value"]) &&
					isRequestId(value.id)
				);
			}
			return (
				ok === false &&
				exactOwnDataFields(value, ["type", "id", "ok", "code", "message"]) &&
				isRequestId(value.id) &&
				typeof value.code === "string" &&
				typeof value.message === "string"
			);
		}
		if (type === "cancel") {
			return (
				exactOwnDataFields(value, ["type", "channel", "id"]) &&
				isWorkerChannelName(value.channel) &&
				isRequestId(value.id)
			);
		}
		return (
			type === "request" &&
			exactOwnDataFields(value, ["type", "channel", "id", "payload"]) &&
			isWorkerChannelName(value.channel) &&
			isRequestId(value.id)
		);
	} catch {
		return false;
	}
}

export function isWorkerReply(value: unknown): value is WorkerReply {
	if (!isRecord(value)) return false;
	try {
		const type = ownDataValue(value, "type");
		if (type === "host-request") {
			return (
				exactOwnDataFields(value, ["type", "id", "payload"]) &&
				isRequestId(value.id)
			);
		}
		if (type === "notification") {
			return (
				exactOwnDataFields(value, ["type", "channel", "value"]) &&
				isWorkerChannelName(value.channel)
			);
		}
		if (type !== "response" && type !== "close-ack") return false;
		const ok = ownDataValue(value, "ok");
		const common = type === "response" ? ["channel"] : [];
		if (ok === true) {
			const expected =
				type === "response"
					? ["type", "channel", "id", "ok", "value"]
					: ["type", "id", "ok"];
			return (
				exactOwnDataFields(value, expected) &&
				isRequestId(value.id) &&
				(common.length === 0 || isWorkerChannelName(value.channel))
			);
		}
		const expected =
			type === "response"
				? ["type", "channel", "id", "ok", "code", "message"]
				: ["type", "id", "ok", "code", "message"];
		return (
			ok === false &&
			exactOwnDataFields(value, expected) &&
			isRequestId(value.id) &&
			(common.length === 0 || isWorkerChannelName(value.channel)) &&
			typeof value.code === "string" &&
			typeof value.message === "string"
		);
	} catch {
		return false;
	}
}

/**
 * Validates the deliberately small vocabulary of the wire and copies it. A file passes as it is: it
 * cannot change, and the browser sends a reference to it.
 */
export function copyWorkerValue(
	value: unknown,
	seen: Set<object> = new Set(),
): unknown {
	if (
		value === undefined ||
		value === null ||
		typeof value === "string" ||
		typeof value === "number" ||
		typeof value === "boolean" ||
		typeof value === "bigint"
	) {
		return value;
	}
	if (typeof value !== "object") {
		throw new WorkerRpcError(
			"invalid-input",
			"The worker boundary accepts only plain data, files and byte arrays.",
		);
	}
	if (value instanceof Blob) return value;
	if (value instanceof Uint8Array) return Uint8Array.from(value);
	if (seen.has(value)) {
		throw new WorkerRpcError(
			"invalid-input",
			"Cyclic worker values are forbidden.",
		);
	}
	seen.add(value);
	try {
		if (Array.isArray(value)) {
			if (Object.getPrototypeOf(value) !== Array.prototype) {
				throw new WorkerRpcError(
					"invalid-input",
					"The worker boundary accepts only ordinary arrays.",
				);
			}
			const descriptors = Object.getOwnPropertyDescriptors(value);
			const keys = Reflect.ownKeys(descriptors);
			if (
				keys.length !== value.length + 1 ||
				keys.some(
					(key) =>
						typeof key !== "string" ||
						(key !== "length" && !/^(0|[1-9]\d*)$/.test(key)),
				)
			) {
				throw new WorkerRpcError(
					"invalid-input",
					"Worker arrays must be dense and have no extra fields.",
				);
			}
			const copy: unknown[] = [];
			for (let index = 0; index < value.length; index += 1) {
				const descriptor = descriptors[String(index)];
				if (
					descriptor === undefined ||
					!descriptor.enumerable ||
					descriptor.get !== undefined ||
					descriptor.set !== undefined
				) {
					throw new WorkerRpcError(
						"invalid-input",
						"Worker arrays accept only enumerable data elements.",
					);
				}
				copy.push(copyWorkerValue(descriptor.value, seen));
			}
			return copy;
		}
		const prototype = Object.getPrototypeOf(value) as object | null;
		if (prototype !== Object.prototype) {
			throw new WorkerRpcError(
				"invalid-input",
				"The worker boundary accepts only plain data, files and byte arrays.",
			);
		}
		if (Object.getOwnPropertySymbols(value).length > 0) {
			throw new WorkerRpcError(
				"invalid-input",
				"Symbol properties are forbidden at the worker boundary.",
			);
		}
		const copy: Record<string, unknown> = {};
		for (const [name, descriptor] of Object.entries(
			Object.getOwnPropertyDescriptors(value),
		)) {
			if (
				!descriptor.enumerable ||
				descriptor.get !== undefined ||
				descriptor.set !== undefined
			) {
				throw new WorkerRpcError(
					"invalid-input",
					"Accessor properties are forbidden at the worker boundary.",
				);
			}
			copy[name] = copyWorkerValue(descriptor.value, seen);
		}
		return copy;
	} finally {
		seen.delete(value);
	}
}
