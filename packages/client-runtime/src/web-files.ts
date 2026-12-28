/**
 * Files in the Worker. The page sends one along with a request or gets one with the answer, and the
 * encrypted content goes to and from the object storage. Core reads, encrypts and checks all of it.
 */

/** The file of the person, as the bindings read it. */
export class FileSource {
	#rest: Blob;

	constructor(file: Blob) {
		this.#rest = file;
	}

	/** Nothing is left once this answers with an empty array. */
	async read(maxBytes: number): Promise<Uint8Array> {
		const part = this.#rest.slice(0, maxBytes);
		this.#rest = this.#rest.slice(maxBytes);
		return new Uint8Array(await part.arrayBuffer());
	}
}

/** An opened file on its way to the page. Core finishes it only together with its answer. */
export class FileTarget {
	#parts: Uint8Array<ArrayBuffer>[] = [];
	file: Blob | undefined;

	write(bytes: Uint8Array<ArrayBuffer>): void {
		this.#parts.push(bytes);
	}

	/** Most answers come without a file. */
	finish(): void {
		if (this.#parts.length > 0) this.file = new Blob(this.#parts);
	}

	discard(): void {
		for (const part of this.#parts) part.fill(0);
		this.#parts = [];
	}
}

export interface ObjectDownload {
	/** Resolves to undefined at the end. */
	next(): Promise<Uint8Array | undefined>;
	cancel(): void;
}

export interface ObjectUpload {
	write(bytes: Uint8Array<ArrayBuffer>): void;
	/** Whether the storage confirmed it. Without an answer it may have arrived all the same. */
	send(): Promise<boolean>;
	cancel(): void;
}

/** The address carries the permission. Nothing else about the person may go to the storage. */
const PRIVATE: RequestInit = {
	mode: "cors",
	credentials: "omit",
	redirect: "error",
	cache: "no-store",
	referrerPolicy: "no-referrer",
};

export class WebObjectStorage {
	readonly #fetch: typeof fetch;

	constructor(request: typeof fetch = globalThis.fetch.bind(globalThis)) {
		this.#fetch = request;
	}

	download(url: string): ObjectDownload {
		const { signal, cancel } = cancellation();
		const opened = this.#fetch(url, { ...PRIVATE, signal }).then((response) => {
			if (!response.ok || response.body === null)
				throw new Error("The storage has no such content.");
			return response.body.getReader();
		});
		// Whoever cancels does not ask again.
		opened.catch(() => {});
		return { next: async () => (await (await opened).read()).value, cancel };
	}

	upload(url: string): ObjectUpload {
		const { signal, cancel } = cancellation();
		// A browser may keep a Blob outside its memory, and no upload has to be a stream.
		const parts: Blob[] = [];
		return {
			write: (bytes) => void parts.push(new Blob([bytes])),
			send: async () => {
				const response = await this.#fetch(url, {
					...PRIVATE,
					signal,
					method: "PUT",
					// Exactly what the address signs. It is good for one file.
					headers: {
						"content-type": "application/octet-stream",
						"if-none-match": "*",
					},
					body: new Blob(parts),
				}).catch(() => undefined);
				if (response === undefined) return false;
				// Something is there already. The Server looks at it, as after a lost answer.
				if (response.status === 412) return false;
				if (!response.ok) throw new Error("The storage refused the content.");
				return true;
			},
			cancel,
		};
	}
}

function cancellation(): { signal: AbortSignal; cancel: () => void } {
	const controller = new AbortController();
	return { signal: controller.signal, cancel: () => controller.abort() };
}
