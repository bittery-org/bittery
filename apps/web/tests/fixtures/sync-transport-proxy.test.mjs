// Runs under Node, like Playwright, which is the only host of this fixture. Bun's HTTP server
// answers an `ftp://` target with 400 itself, so the request would never reach the proxy.
import assert from "node:assert/strict";
import { once } from "node:events";
import { createServer, request } from "node:http";
import { test } from "node:test";
import { createSyncTransportProxy } from "./sync-transport-proxy.ts";

function throughProxy(proxy, target) {
	return new Promise((resolve, reject) => {
		const upstream = request(proxy, { path: target }, resolve);
		upstream.on("error", reject);
		upstream.end();
	});
}

async function body(response) {
	const chunks = [];
	for await (const chunk of response) chunks.push(Buffer.from(chunk));
	return Buffer.concat(chunks).toString();
}

test("API fault terminates a held stream, denies reconnects, preserves assets, and recovers", async () => {
	let apiRequests = 0;
	const server = createServer((request, response) => {
		if (request.url === "/api/v1/sync/events") {
			apiRequests += 1;
			response.writeHead(200, { "content-type": "text/event-stream" });
			response.write("event: connected\ndata: {}\n\n");
		} else {
			response.end("asset bytes");
		}
	});
	server.listen(0, "127.0.0.1");
	await once(server, "listening");
	const target = `http://127.0.0.1:${server.address().port}`;
	const proxy = await createSyncTransportProxy();
	try {
		for (const invalid of ["/origin-form", "ftp://127.0.0.1/file"]) {
			await assert.rejects(throughProxy(proxy.url, invalid));
		}
		const held = await throughProxy(proxy.url, `${target}/api/v1/sync/events`);
		assert.equal(held.statusCode, 200);
		const [chunk] = await once(held, "data");
		assert.equal(chunk.toString(), "event: connected\ndata: {}\n\n");
		// Node also reports the abort as an error on the response.
		held.on("error", () => {});
		const disconnected = once(held, "aborted");
		proxy.setOffline(true);
		await disconnected;
		await assert.rejects(
			throughProxy(proxy.url, `${target}/api/v1/sync/events`),
		);
		assert.equal(apiRequests, 1);
		assert.equal(
			await body(await throughProxy(proxy.url, `${target}/asset.js`)),
			"asset bytes",
		);
		proxy.setOffline(false);
		const reconnected = await throughProxy(
			proxy.url,
			`${target}/api/v1/sync/events`,
		);
		assert.equal(reconnected.statusCode, 200);
		assert.equal(apiRequests, 2);
		reconnected.destroy();
	} finally {
		await proxy.close();
		server.closeAllConnections();
		await new Promise((resolve) => server.close(resolve));
	}
});
