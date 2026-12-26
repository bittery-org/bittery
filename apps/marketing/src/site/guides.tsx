import { Icon } from "./icons";
import { type Lang, translator } from "./language";
import { guidePath, PAGES } from "./links";
import { type Article, renderMarkdown } from "./markdown";

const FILES = import.meta.glob<string>("../content/*/docs/*/*.md", {
	query: "?raw",
	import: "default",
	eager: true,
});

interface Guide extends Article {
	/** "self-hosting/configuration", the same in both languages. */
	slug: string;
	group: string;
	href: string;
}
interface Group {
	id: string;
	name: string;
	summary: string;
	guides: Guide[];
}

/** In the order in which people need them. */
const groupsOf = (lang: Lang): Group[] => {
	const t = translator(lang);
	const names = [
		[
			"self-hosting",
			t("Server", "Server"),
			t(
				"Set up your server, connect to it, and keep it up to date.",
				"Einrichten, erreichbar machen, aktuell halten.",
			),
		],
		[
			"getting-started",
			t("Getting started", "Erste Schritte"),
			t(
				"Create an account, import your passwords, and set up autofill.",
				"Konto anlegen, Passwörter mitbringen, ausfüllen lassen.",
			),
		],
		[
			"account",
			t("Account", "Konto"),
			t("Your master password and devices.", "Master-Passwort und Geräte."),
		],
		[
			"security",
			t("Security", "Sicherheit"),
			t(
				"How Bittery encrypts your data and who you trust.",
				"Wie Bittery verschlüsselt und wem du vertraust.",
			),
		],
	];
	const all = Object.entries(FILES).flatMap(([path, source]): Guide[] => {
		const [, language, slug] =
			/content\/(\w+)\/docs\/(.+)\.md$/.exec(path) ?? [];
		if (language !== lang) return [];
		const article = renderMarkdown(source, lang);
		const group = slug.split("/")[0];
		return [{ ...article, slug, group, href: guidePath(lang, slug) }];
	});
	return names.map(([id, name, summary]) => ({
		id,
		name,
		summary,
		guides: all.filter((g) => g.group === id).sort((a, b) => a.order - b.order),
	}));
};
const GROUPS = { en: groupsOf("en"), de: groupsOf("de") };

/** The guides are the same in both languages. */
export const guideSlugs = () =>
	GROUPS.en.flatMap((group) => group.guides.map((guide) => guide.slug));

export const findGuide = (lang: Lang, slug: string) =>
	GROUPS[lang].flatMap((group) => group.guides).find((g) => g.slug === slug);

/** The overview of the docs. */
export const GuideGroups = ({ lang }: { lang: Lang }) =>
	GROUPS[lang].map(({ id, name, summary, guides }) => (
		<section className="guide-group" key={id}>
			<div>
				<h2>{name}</h2>
				<p>{summary}</p>
			</div>
			<ul>
				{guides.map((guide) => (
					<li key={guide.slug}>
						<a href={guide.href}>
							<b>{guide.title}</b>
							<span>{guide.description}</span>
						</a>
					</li>
				))}
			</ul>
		</section>
	));

/** What the search looks through, see scripts/docs.ts. */
export const GuideIndex = ({ lang }: { lang: Lang }) => {
	const index = GROUPS[lang].flatMap(({ name, guides }) =>
		guides.map((guide) => ({
			title: guide.title,
			summary: guide.description,
			group: name,
			href: guide.href,
			headings: guide.headings.map(({ text, id }) => [text, id]),
		})),
	);
	return (
		<script
			type="application/json"
			id="guides"
			// biome-ignore lint/security/noDangerouslySetInnerHtml: our own guides
			dangerouslySetInnerHTML={{
				__html: JSON.stringify(index).replaceAll("<", "\\u003c"),
			}}
		/>
	);
};

const AllGuides = ({ lang, current }: { lang: Lang; current: Guide }) => (
	<>
		<a className="guide-search" href={`${PAGES.docs[lang]}#search`}>
			<Icon name="search" />
			{translator(lang)("Find a guide", "Anleitung suchen")}
		</a>
		{GROUPS[lang].map(({ id, name, guides }) => (
			<div key={id}>
				<h2>{name}</h2>
				<ul>
					{guides.map(({ slug, href, title }) => (
						<li key={slug}>
							<a
								href={href}
								aria-current={slug === current.slug ? "page" : undefined}
							>
								{title}
							</a>
						</li>
					))}
				</ul>
			</div>
		))}
	</>
);
const Contents = ({ lang, guide }: { lang: Lang; guide: Guide }) => {
	const headings = guide.headings.filter((h) => h.level === 2);
	if (!headings.length) return null;
	return (
		<>
			<h2>{translator(lang)("On this page", "Auf dieser Seite")}</h2>
			<ul>
				{headings.map(({ id, text }) => (
					<li key={id}>
						<a href={`#${id}`}>{text}</a>
					</li>
				))}
			</ul>
		</>
	);
};

export const GuidePage = ({ lang, guide }: { lang: Lang; guide: Guide }) => {
	const t = translator(lang);
	const all = GROUPS[lang].flatMap((group) => group.guides);
	const at = all.indexOf(guide);
	const [previous, next] = [all[at - 1], all[at + 1]];
	const group = GROUPS[lang].find((g) => g.id === guide.group);
	const allGuides = t("All guides", "Alle Anleitungen");
	const onThisPage = t("On this page", "Auf dieser Seite");
	return (
		<>
			<nav className="guide-nav" aria-label={allGuides}>
				<AllGuides lang={lang} current={guide} />
			</nav>
			<details className="guide-menu">
				<summary>
					<Icon name="list-order" />
					<span>{t("Contents", "Inhalt")}</span>
					<Icon name="chevron-down" />
				</summary>
				<div className="guide-menu-inner">
					<nav aria-label={onThisPage}>
						<Contents lang={lang} guide={guide} />
					</nav>
					<nav aria-label={allGuides}>
						<AllGuides lang={lang} current={guide} />
					</nav>
				</div>
			</details>
			<article className="text" id="text">
				<p className="breadcrumb">
					<a href={PAGES.docs[lang]}>{t("Docs", "Dokumentation")}</a>{" "}
					<span aria-hidden="true">/</span> {group?.name}
				</p>
				<h1>{guide.title}</h1>
				<p className="standfirst">{guide.description}</p>
				<Html html={guide.html} />
				<nav
					className="pager"
					aria-label={t("More guides", "Weitere Anleitungen")}
				>
					{previous && (
						<a href={previous.href} rel="prev">
							<small>{t("Back", "Zurück")}</small>
							<span>{previous.title}</span>
						</a>
					)}
					{next && (
						<a className="to-next" href={next.href} rel="next">
							<small>{t("Continue", "Weiter")}</small>
							<span>{next.title}</span>
						</a>
					)}
				</nav>
			</article>
			<nav className="guide-toc" aria-label={onThisPage}>
				<Contents lang={lang} guide={guide} />
			</nav>
		</>
	);
};

/** Our own Markdown, already rendered. */
export const Html = ({ html }: { html: string }) => (
	<div
		className="prose"
		// biome-ignore lint/security/noDangerouslySetInnerHtml: our own texts
		dangerouslySetInnerHTML={{ __html: html }}
	/>
);
