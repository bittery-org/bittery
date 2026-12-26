import { Marked, type Tokens } from "marked";
import { type Lang, translator } from "./language";
import { keepTermsTogether } from "./terms";

// The guides, the imprint and the privacy policy are Markdown. On top of it: a quote that starts with "**Important:**"
// is a callout, a list whose items all start with something bold is a list of steps, and a table turns into a list on a
// phone.

export interface Article {
	title: string;
	description: string;
	order: number;
	html: string;
	headings: { level: number; text: string; id: string }[];
}

const escapeHtml = (text: string) =>
	text
		.replaceAll("&", "&amp;")
		.replaceAll("<", "&lt;")
		.replaceAll(">", "&gt;")
		.replaceAll('"', "&quot;");

const UMLAUTS: Record<string, string> = { ä: "ae", ö: "oe", ü: "ue", ß: "ss" };
const slugOf = (text: string) =>
	text
		.toLowerCase()
		.replace(/[äöüß]/g, (letter) => UMLAUTS[letter])
		.normalize("NFKD")
		.replace(/[^a-z0-9]+/g, "-")
		.replace(/^-|-$/g, "");
/** Without backticks, asterisks and links. */
const plain = (markdown: string) =>
	markdown
		.replace(/`([^`]+)`/g, "$1")
		.replace(/\*\*([^*]+)\*\*/g, "$1")
		.replace(/\[([^\]]+)\]\([^)]+\)/g, "$1");
const icon = (name: string, className = "i") =>
	`<svg class="${className}" aria-hidden="true"><use href="#i-${name}"/></svg>`;

const parseHead = (source: string) => {
	const [, head = "", body = source] =
		/^---\n([\s\S]*?)\n---\n([\s\S]*)$/.exec(source) ?? [];
	const field = (name: string) =>
		new RegExp(`^${name}: *(.*)$`, "m").exec(head)?.[1] ?? "";
	return { field, body };
};

const CALLOUT =
	/^\*\*(Note|Tip|Important|Warning|Hinweis|Tipp|Wichtig|Achtung):?\*\*:?\s*/;
const SERIOUS = /Important|Warning|Wichtig|Achtung/;

export const renderMarkdown = (source: string, lang: Lang): Article => {
	const t = translator(lang);
	const { field, body } = parseHead(source);
	const headings: Article["headings"] = [];
	const markdown = new Marked();

	markdown.use({
		renderer: {
			heading({ tokens, depth, text }) {
				const name = plain(text);
				const taken = headings.filter((h) => h.id.startsWith(slugOf(name)));
				const id = slugOf(name) + (taken.length ? `-${taken.length + 1}` : "");
				headings.push({ level: depth, text: name, id });
				return `<h${depth} id="${id}">${this.parser.parseInline(tokens)}</h${depth}>`;
			},
			text(token) {
				if ("tokens" in token && token.tokens)
					return this.parser.parseInline(token.tokens);
				return keepTermsTogether(escapeHtml(token.text));
			},
			codespan({ text }) {
				// Short code stays on one line. Long code may break after a separator.
				const code = escapeHtml(text);
				if (text.length < 25) return `<code class="nowrap">${code}</code>`;
				return `<code>${code.replace(/([/_=.:,-])(?=[^\s<])/g, "$1<wbr>")}</code>`;
			},
			code({ text }) {
				const lines = escapeHtml(text)
					.split("\n")
					.map((line) => (/^\s*#(?!!)/.test(line) ? `<i>${line}</i>` : line));
				const label = `<span class="sr-only">${t("Copy", "Kopieren")}</span>`;
				return `<div class="code"><pre tabindex="0"><code>${lines.join("\n")}</code></pre><button type="button" class="round" data-copy>${icon("copy")}${icon("check", "i when-done")}${label}</button></div>`;
			},
			blockquote({ text }) {
				const kind = CALLOUT.exec(text)?.[1] ?? t("Note", "Hinweis");
				const isSerious = SERIOUS.test(kind);
				const content = this.parser.parse(
					markdown.lexer(text.replace(CALLOUT, "")),
				);
				return `<div class="callout${isSerious ? " important" : ""}" role="note">${icon(isSerious ? "triangle-alert" : "circle-alert")}<div><strong class="sr-only">${kind}:</strong>${content}</div></div>`;
			},
			list({ ordered, items }) {
				const isSteps = ordered && items.every((i) => i.text.startsWith("**"));
				const content = items.map((item) => {
					const tokens = isSteps
						? item.tokens.map((token) =>
								token.type === "text" ? { ...token, type: "paragraph" } : token,
							)
						: item.tokens;
					return `<li>${this.parser.parse(tokens as Tokens.Generic[])}</li>`;
				});
				const tag = ordered ? "ol" : "ul";
				return `<${tag}${isSteps ? ' class="steps"' : ""}>${content.join("")}</${tag}>`;
			},
			table({ header, rows }) {
				const inline = (cell: Tokens.TableCell) =>
					this.parser.parseInline(cell.tokens);
				const head = header
					.map((cell) => `<th scope="col">${inline(cell)}</th>`)
					.join("");
				const body = rows.map(([first, ...rest]) => {
					const cells = rest.map(
						(cell, i) =>
							`<td data-column="${escapeHtml(plain(header[i + 1].text))}">${inline(cell)}</td>`,
					);
					return `<tr><th scope="row">${inline(first)}</th>${cells.join("")}</tr>`;
				});
				return `<div class="table"><table><thead><tr>${head}</tr></thead><tbody>${body.join("")}</tbody></table></div>`;
			},
		},
	});
	const html = markdown.parse(body, { async: false });
	return {
		title: field("title") || (headings[0]?.text ?? ""),
		description: field("description"),
		order: Number(field("order")) || 99,
		html,
		headings,
	};
};
