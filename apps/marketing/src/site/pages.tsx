import { notFound, useParams } from "@tanstack/react-router";
import { Apps } from "../pages/apps";
import { Docs } from "../pages/docs";
import { Home } from "../pages/home";
import { NotFound } from "../pages/not-found";
import { Security } from "../pages/security";
import { findGuide, GuidePage, Html } from "./guides";
import { head, STYLES } from "./head";
import { type Lang, translator } from "./language";
import { Layout } from "./layout";
import { guidePath, PAGES, type PageName } from "./links";
import { renderMarkdown } from "./markdown";

// The two languages have routes of their own, because their addresses differ. Everything else about a page is here.

const TITLES: Record<
	PageName,
	(t: ReturnType<typeof translator>) => { title: string; description: string }
> = {
	home: (t) => ({
		title: t(
			"Bittery: A password manager on your own server",
			"Bittery: der Passwort-Manager auf deinem eigenen Server",
		),
		description: t(
			"Bittery is an open-source password manager you run on your own server. Use it on your own, with family, or with your team.",
			"Bittery ist ein Open-Source-Passwort-Manager, den du selbst betreibst. Für dich, deine Familie und dein Team.",
		),
	}),
	security: (t) => ({
		title: t("Security: Bittery", "Sicherheit: Bittery"),
		description: t(
			"What Bittery encrypts, what your server can read, and when you need to trust it.",
			"Was Bittery verschlüsselt, was dein Server lesen kann und wo du ihm vertraust.",
		),
	}),
	apps: (t) => ({
		title: "Apps: Bittery",
		description: t(
			"Use Bittery on the web, on your desktop, on iPhone or Android, or as a browser extension.",
			"Bittery im Browser, am Rechner, als Browser-Erweiterung, auf dem iPhone und auf Android.",
		),
	}),
	docs: (t) => ({
		title: t("Docs: Bittery", "Dokumentation: Bittery"),
		description: t(
			"Learn how to set up a server, import your passwords, install the browser extension, and more.",
			"Server einrichten, Passwörter importieren, die Erweiterung installieren: alle Anleitungen zu Bittery.",
		),
	}),
	imprint: (t) => ({
		title: t("Imprint: Bittery", "Impressum: Bittery"),
		description: t(
			"Who runs Bittery and this website.",
			"Wer hinter Bittery und dieser Website steht.",
		),
	}),
	privacy: (t) => ({
		title: t("Privacy: Bittery", "Datenschutz: Bittery"),
		description: t(
			"What this website stores and what stays with you when you use Bittery.",
			"Was diese Website speichert und was in Bittery bei dir bleibt.",
		),
	}),
};

const CONTENT = { home: Home, security: Security, apps: Apps, docs: Docs };
export const pageRoute = (page: keyof typeof CONTENT, lang: Lang) => {
	const Content = CONTENT[page];
	const paths = PAGES[page];
	return {
		head: () =>
			head({
				...TITLES[page](translator(lang)),
				lang,
				paths,
				kind: page === "home" ? "home" : "page",
			}),
		component: () => (
			<Layout lang={lang} page={page} paths={paths}>
				<Content lang={lang} />
			</Layout>
		),
	};
};

const LEGAL = import.meta.glob<string>("../content/*/*.md", {
	query: "?raw",
	import: "default",
	eager: true,
});
export const legalRoute = (page: "imprint" | "privacy", lang: Lang) => {
	const paths = PAGES[page];
	const { html } = renderMarkdown(LEGAL[`../content/${lang}/${page}.md`], lang);
	return {
		head: () =>
			head({ ...TITLES[page](translator(lang)), lang, paths, kind: "text" }),
		component: () => (
			<Layout lang={lang} page={page} paths={paths} className="legal wrap">
				<article className="text">
					<Html html={html} />
				</article>
			</Layout>
		),
	};
};

export const guideRoute = (lang: Lang) => {
	const pathsOf = (slug: string) => ({
		en: guidePath("en", slug),
		de: guidePath("de", slug),
	});
	return {
		beforeLoad: ({ params }: { params: { _splat?: string } }) => {
			if (!findGuide(lang, params._splat ?? "")) throw notFound();
		},
		head: ({ params }: { params: { _splat?: string } }) => {
			const slug = params._splat ?? "";
			const guide = findGuide(lang, slug);
			if (!guide) return {};
			return head({
				lang,
				title: `${guide.title}: Bittery`,
				description: guide.description,
				paths: pathsOf(slug),
				kind: "text",
			});
		},
		component: () => {
			const { _splat: slug = "" } = useParams({ strict: false });
			const guide = findGuide(lang, slug);
			if (!guide) return null;
			return (
				<Layout
					lang={lang}
					page="docs"
					paths={pathsOf(slug)}
					className="guide wrap"
				>
					<GuidePage lang={lang} guide={guide} />
				</Layout>
			);
		},
	};
};

/** No route has matched, so there is no head either. React moves these into it. */
export const NotFoundPage = ({ lang }: { lang: Lang }) => (
	<>
		<title>
			{translator(lang)(
				"Page not found: Bittery",
				"Seite nicht gefunden: Bittery",
			)}
		</title>
		<meta name="robots" content="noindex" />
		{STYLES.text.map((href) => (
			<link rel="stylesheet" href={href} precedence="default" key={href} />
		))}
		<Layout lang={lang} paths={PAGES.home}>
			<NotFound lang={lang} />
		</Layout>
	</>
);
