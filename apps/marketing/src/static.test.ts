import { beforeAll, expect, test } from "bun:test";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { SITE } from "./site/links";

const ROOT = join(import.meta.dir, "..");
const read = (file: string) =>
	readFileSync(join(ROOT, ".output/public", file), "utf8");

beforeAll(() => {
	const build = Bun.spawnSync(["pnpm", "run", "build"], {
		cwd: ROOT,
		// Bun sets NODE_ENV to "test", which would build React for development.
		env: { ...process.env, NODE_ENV: "production" },
	});
	if (!build.success) throw new Error(build.stderr.toString());
}, 120_000);

test("the build ships no server", () => {
	expect(existsSync(join(ROOT, ".output/server"))).toBe(false);
});

test("every page in the sitemap has its own HTML file", () => {
	const urls = [...read("sitemap.xml").matchAll(/<loc>(.*?)<\/loc>/g)].map(
		(match) => match[1],
	);
	expect(urls).toContain(`${SITE}/`);
	expect(urls).toContain(`${SITE}/de/docs/self-hosting/docker-compose`);
	for (const url of urls) {
		const html = read(join(new URL(url).pathname, "index.html"));
		expect(html).toContain(`rel="canonical" href="${url}"`);
	}
});

test("Railway can redirect old addresses and serve localized 404 pages", () => {
	const rules = read("_redirects");
	expect(rules).toContain("/download /apps 301");
	expect(rules).toContain("/de/* /de/404.html 404");
	expect(read("404.html")).toContain("Page not found: Bittery");
	expect(read("de/404.html")).toContain("Seite nicht gefunden: Bittery");
});
