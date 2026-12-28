import { describe, expect, test } from "bun:test";
import { FileSource, FileTarget, WebObjectStorage } from "./web-files";

const bytes = (text: string) => new TextEncoder().encode(text);
const text = (chunk: Uint8Array | undefined) => new TextDecoder().decode(chunk);

/** A storage that answers with `answer` and remembers what it was asked. */
function storage(answer: () => Promise<Response>) {
	const asked: { url: string; init: RequestInit }[] = [];
	const objects = new WebObjectStorage((async (url, init) => {
		asked.push({ url: String(url), init: init ?? {} });
		return answer();
	}) as typeof fetch);
	return { objects, asked };
}

test("a file is read in parts, and then nothing is left", async () => {
	const source = new FileSource(new Blob(["passport"]));
	expect(text(await source.read(5))).toBe("passp");
	expect(text(await source.read(5))).toBe("ort");
	expect(await source.read(5)).toHaveLength(0);
});

test("an opened file exists only once Core finished it, and is wiped otherwise", async () => {
	const finished = new FileTarget();
	finished.write(bytes("pass"));
	finished.write(bytes("port"));
	finished.finish();
	finished.discard();
	expect(await finished.file?.text()).toBe("passport");

	const abandoned = new FileTarget();
	const secret = bytes("secret");
	abandoned.write(secret);
	abandoned.discard();
	expect(abandoned.file).toBeUndefined();
	expect(secret).toEqual(new Uint8Array(6));
});

describe("the object storage", () => {
	test("gives the content of a download until it ends", async () => {
		const { objects, asked } = storage(async () => new Response("sealed"));
		const download = objects.download("https://storage.test/signed?a=1");
		expect(text(await download.next())).toBe("sealed");
		expect(await download.next()).toBeUndefined();
		expect(asked).toHaveLength(1);
		expect(asked[0]).toMatchObject({
			url: "https://storage.test/signed?a=1",
			init: { credentials: "omit", referrerPolicy: "no-referrer" },
		});
	});

	test("a download that is refused or cut off fails", async () => {
		for (const answer of [
			async () => new Response("no", { status: 403 }),
			async () => Promise.reject(new TypeError("offline")),
			async () =>
				new Response(
					new ReadableStream({
						pull: (stream) => stream.error(new TypeError("cut off")),
					}),
				),
		]) {
			const { objects } = storage(answer);
			await expect(objects.download("https://s.test").next()).rejects.toThrow();
		}
	});

	test("sends an upload as one body, and says what the storage answered", async () => {
		const upload = async (answer: () => Promise<Response>) => {
			const { objects, asked } = storage(answer);
			const upload = objects.upload("https://storage.test/signed");
			upload.write(bytes("sea"));
			upload.write(bytes("led"));
			expect(asked).toHaveLength(0);
			const sent = upload.send();
			const init = asked[0]?.init ?? {};
			expect(init.method).toBe("PUT");
			expect(init.headers).toEqual({
				"content-type": "application/octet-stream",
				"if-none-match": "*",
			});
			expect(await (init.body as Blob).text()).toBe("sealed");
			return sent;
		};
		expect(await upload(async () => new Response())).toBe(true);
		expect(await upload(() => Promise.reject(new TypeError("cut")))).toBe(
			false,
		);
		// Something is there already, so perhaps this file.
		expect(await upload(async () => new Response(null, { status: 412 }))).toBe(
			false,
		);
		await expect(
			upload(async () => new Response(null, { status: 403 })),
		).rejects.toThrow();
	});

	test("letting go ends the transfer", () => {
		const { objects, asked } = storage(() => new Promise(() => {}));
		objects.download("https://storage.test").cancel();
		const upload = objects.upload("https://storage.test");
		void upload.send();
		upload.cancel();
		expect(asked.map(({ init }) => init.signal?.aborted)).toEqual([true, true]);
	});
});
