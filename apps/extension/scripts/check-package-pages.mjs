import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";

// A page that the build only copies still loads its source, which is not in the package.
const dist = resolve(process.argv[2] ?? join(import.meta.dirname, "../dist"));
const manifest = JSON.parse(readFileSync(join(dist, "manifest.json"), "utf8"));
const pages = readdirSync(dist).filter((file) => file.endsWith(".html"));

const missing = [
	manifest.action.default_popup,
	...(manifest.web_accessible_resources ?? []).flatMap(
		({ resources }) => resources,
	),
]
	.filter((file) => !file.includes("*") && !existsSync(join(dist, file)))
	.map((file) => `manifest.json -> ${file}`);
for (const page of pages) {
	const html = readFileSync(join(dist, page), "utf8");
	const links = [...html.matchAll(/\s(?:src|href)=["']([^"'#?]+)/g)];
	for (const [, link] of links) {
		const { pathname } = new URL(link, `https://package/${page}`);
		if (!existsSync(join(dist, pathname))) missing.push(`${page} -> ${link}`);
	}
}
if (missing.length > 0) {
	throw new Error(
		`Release package points to files it does not contain:\n${missing.join("\n")}`,
	);
}
console.log(`Release package pages checked: ${pages.length} pages`);
