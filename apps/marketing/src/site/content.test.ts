import { describe, expect, test } from "bun:test";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import type { Lang } from "./language";
import { guidePath, PAGES } from "./links";
import { renderMarkdown } from "./markdown";

const CONTENT = join(import.meta.dir, "../content");
const filesOf = (lang: Lang) =>
	readdirSync(join(CONTENT, lang), { recursive: true, encoding: "utf8" })
		.filter((file) => file.endsWith(".md"))
		.sort();
const read = (lang: Lang, file: string) =>
	renderMarkdown(readFileSync(join(CONTENT, lang, file), "utf8"), lang);

/** Every address of a language, with the places in it that a link can lead to. */
const addressesOf = (lang: Lang) => {
	const addresses = new Map<string, string[]>(
		Object.values(PAGES).map((paths) => [paths[lang], []]),
	);
	for (const file of filesOf(lang)) {
		const slug = /^docs\/(.+)\.md$/.exec(file)?.[1];
		if (!slug) continue;
		const { headings } = read(lang, file);
		addresses.set(
			guidePath(lang, slug),
			headings.map((heading) => heading.id),
		);
	}
	return addresses;
};

describe("the guides", () => {
	test("exist in both languages", () => {
		expect(filesOf("de")).toEqual(filesOf("en"));
	});

	test.each(["en", "de"] as const)(
		"lead somewhere with every link (%s)",
		(lang) => {
			const addresses = addressesOf(lang);
			const broken = filesOf(lang).flatMap((file) => {
				const { html } = read(lang, file);
				const links = [...html.matchAll(/href="([/#][^"]*)"/g)].map(
					(m) => m[1],
				);
				return links
					.filter((link) => {
						if (link.startsWith("#i-")) return false;
						const [path, id] = link.split("#");
						const own = guidePath(
							lang,
							file.slice("docs/".length, -".md".length),
						);
						const places = addresses.get(path || own);
						return !places || (id !== undefined && !places.includes(id));
					})
					.map((link) => `${file}: ${link}`);
			});
			expect(broken).toEqual([]);
		},
	);

	test("have a title and a summary", () => {
		for (const lang of ["en", "de"] as const)
			for (const file of filesOf(lang).filter((f) => f.startsWith("docs/"))) {
				const { title, description } = read(lang, file);
				expect({ file, title, description }).toEqual({
					file,
					title: expect.stringMatching(/./),
					description: expect.stringMatching(/./),
				});
			}
	});

	test("keep the place that the web app links to", () => {
		// packages/app/src/admin/mail-row.tsx
		expect(addressesOf("en").get("/docs/self-hosting/configuration")).toContain(
			"email",
		);
	});
});

describe("Markdown", () => {
	const html = (source: string) =>
		renderMarkdown(source, "en").html.replace(/\n(?=<)/g, "");

	test("a quote with a bold first word is a callout", () => {
		const callout = html("> **Important:** Keep the *kit*.");
		expect(callout).toContain('<div class="callout important" role="note">');
		expect(callout).toContain("<p>Keep the <em>kit</em>.</p>");
		expect(html("> Only a remark.")).toContain(
			'<div class="callout" role="note">',
		);
	});

	test("a numbered list is a list of steps only if every item starts with something bold", () => {
		expect(html("1. **Open it.** Then wait.\n2. **Close it.**")).toBe(
			'<ol class="steps"><li><p><strong>Open it.</strong> Then wait.</p></li><li><p><strong>Close it.</strong></p></li></ol>',
		);
		expect(html("1. **Open it.**\n2. Close it.")).not.toContain("steps");
	});

	test("a cell knows the name of its column, for narrow screens", () => {
		const table = html("| Name | `Default` |\n|---|---|\n| `PORT` | 3000 |");
		expect(table).toContain(
			'<th scope="row"><code class="nowrap">PORT</code></th>',
		);
		expect(table).toContain('<td data-column="Default">3000</td>');
	});

	test("headings with the same text get different ids, and umlauts are written out", () => {
		const { headings } = renderMarkdown("## Geräte\n\n## Geräte", "de");
		expect(headings.map((h) => h.id)).toEqual(["geraete", "geraete-2"]);
	});

	test("code shows what was written", () => {
		expect(html('```bash\n# a comment\necho "<$HOME>" && ls\n```')).toContain(
			"<code><i># a comment</i>\necho &quot;&lt;$HOME&gt;&quot; &amp;&amp; ls</code>",
		);
	});
});
