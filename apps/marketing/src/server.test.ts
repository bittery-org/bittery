import { afterAll, beforeAll, expect, test } from "bun:test";
import { join } from "node:path";

const ROOT = join(import.meta.dir, "..");
// Bun says "test" here, and React would then be built for development.
const env = { ...process.env, NODE_ENV: "production" };
let server: Bun.Subprocess | undefined;
let origin = "";

beforeAll(async () => {
	const build = Bun.spawnSync(["pnpm", "run", "build"], { cwd: ROOT, env });
	if (!build.success) throw new Error(build.stderr.toString());
	const free = Bun.serve({ port: 0, fetch: () => new Response() });
	origin = `http://127.0.0.1:${free.port}`;
	await free.stop(true);
	server = Bun.spawn(["node", ".output/server/index.mjs"], {
		cwd: ROOT,
		env: { ...env, PORT: new URL(origin).port },
		stdout: "ignore",
	});
	for (let tries = 0; tries < 100; tries++) {
		if (await fetch(origin).catch(() => null)) return;
		await Bun.sleep(100);
	}
	throw new Error("The server did not start.");
}, 120_000);

afterAll(() => server?.kill());

test.each(["/", "/de", "/docs/self-hosting/docker-compose", "/de/impressum"])(
	"sends %s compressed, as the file from the build",
	async (path) => {
		const page = await fetch(origin + path, {
			headers: { "Accept-Encoding": "br" },
			decompress: false,
		});
		expect(page.status).toBe(200);
		expect(page.headers.get("content-type")).toContain("text/html");
		expect(page.headers.get("content-encoding")).toBe("br");
		expect(page.headers.get("etag")).toBeTruthy();
	},
);
