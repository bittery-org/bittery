import type { ReactNode } from "react";
import { Icon, Symbols, Wordmark } from "./icons";
import { LANGUAGES, type Lang, translator } from "./language";
import { GITHUB, PAGES, type PageName } from "./links";

/** Where somebody is. A guide belongs to the docs, and a page that does not exist belongs to nothing. */
export interface Place {
	lang: Lang;
	page?: PageName;
	/** The same page in both languages. */
	paths: Record<Lang, string>;
}

/** To the same page in the other language. Nobody is redirected. */
const LanguageSwitch = ({ lang, paths }: Place) => (
	<span className="language">
		{(["de", "en"] as const).map((other) => [
			other === "en" && (
				<i aria-hidden="true" key="slash">
					/
				</i>
			),
			other === lang ? (
				<b lang={other} key={other}>
					{LANGUAGES[other]}
				</b>
			) : (
				<a href={paths[other]} lang={other} hrefLang={other} key={other}>
					{LANGUAGES[other]}
				</a>
			),
		])}
	</span>
);

const HomeLink = ({ lang, page }: Place) => {
	const t = translator(lang);
	return page === "home" ? (
		<a
			className="logo-link"
			href="#top"
			aria-label={t("Bittery, back to top", "Bittery, zum Anfang")}
		>
			<Wordmark />
		</a>
	) : (
		<a
			className="logo-link"
			href={PAGES.home[lang]}
			aria-label={t("Bittery, home", "Bittery, zur Startseite")}
		>
			<Wordmark />
		</a>
	);
};

const Header = (place: Place) => {
	const { lang, page, paths } = place;
	const t = translator(lang);
	const home = PAGES.home[lang];
	const links = [
		["home", `${home}#sign-in`, t("Features", "Funktionen")],
		["security", PAGES.security[lang], t("Security", "Sicherheit")],
		["apps", PAGES.apps[lang], "Apps"],
		["docs", PAGES.docs[lang], t("Docs", "Dokumentation")],
	];
	return (
		<header className="header wrap">
			<HomeLink {...place} />
			<nav
				className="header-nav"
				id="menu"
				aria-label={t("Main navigation", "Seiten")}
			>
				{links.map(([name, href, text]) => {
					// In a guide the docs are the section, not the page itself.
					const isExact = href.split("#")[0] === paths[lang];
					const current = isExact ? "page" : "true";
					return (
						<a
							href={href}
							aria-current={name === page ? current : undefined}
							key={name}
						>
							{text}
						</a>
					);
				})}
				<a href={GITHUB}>GitHub</a>
				<LanguageSwitch {...place} />
			</nav>
			<div className="header-end">
				<button
					type="button"
					className="round"
					id="theme"
					aria-label={t("Switch to light mode", "Helle Farben")}
				>
					<Icon name="sun-moon" />
				</button>
				<a className="button" href={`${home}#setup`}>
					{t("Set up a server", "Server einrichten")}
				</a>
				<button
					type="button"
					className="round narrow-only"
					id="menu-button"
					aria-label={t("Menu", "Menü")}
					aria-expanded="false"
					aria-controls="menu"
				>
					<Icon name="menu" />
					<Icon name="x" className="shut" />
				</button>
			</div>
		</header>
	);
};

const Footer = (place: Place) => {
	const { lang } = place;
	const t = translator(lang);
	const { home, security, apps, docs, imprint, privacy } = PAGES;
	return (
		<footer className="footer">
			<div className="footer-inner wrap">
				<HomeLink {...place} />
				<nav className="footer-links" aria-label={t("Footer", "Fuß")}>
					<div className="wide-only">
						<h2>Bittery</h2>
						<a href={`${home[lang]}#sign-in`}>{t("Features", "Funktionen")}</a>
						<a href={security[lang]}>{t("Security", "Sicherheit")}</a>
						<a href={`${home[lang]}#sharing`}>{t("Share", "Teilen")}</a>
						<a href={`${home[lang]}#setup`}>
							{t("Set up a server", "Server einrichten")}
						</a>
					</div>
					<div>
						<h2>Apps</h2>
						<a href={`${apps[lang]}#desktop`}>Desktop</a>
						<a href={`${apps[lang]}#browser`}>
							{t("Browser extension", "Browser-Erweiterung")}
						</a>
						<a href={`${apps[lang]}#iphone`}>iPhone</a>
						<a href={`${apps[lang]}#android`}>Android</a>
					</div>
					<div>
						<h2>{t("Help", "Hilfe")}</h2>
						<a href={docs[lang]}>{t("Docs", "Dokumentation")}</a>
						<a href={`${home[lang]}#faq`}>{t("FAQ", "Häufige Fragen")}</a>
						<a href={`${security[lang]}#report`}>
							{t("Report a vulnerability", "Lücke melden")}
						</a>
						<a href={GITHUB}>GitHub</a>
					</div>
				</nav>
				<p className="footer-end">
					<a href={imprint[lang]}>{t("Imprint", "Impressum")}</a>
					<a href={privacy[lang]}>{t("Privacy", "Datenschutz")}</a>
					<LanguageSwitch {...place} />
					<button type="button" id="motion">
						{t("Pause animations", "Animationen anhalten")}
					</button>
				</p>
			</div>
		</footer>
	);
};

export const Layout = ({
	className,
	children,
	...place
}: Place & { className?: string; children: ReactNode }) => {
	const t = translator(place.lang);
	return (
		<>
			<Symbols />
			<a className="skip-link" href="#content">
				{t("Skip to content", "Zum Inhalt")}
			</a>
			<Header {...place} />
			<main id="content" className={className}>
				{children}
			</main>
			<Footer {...place} />
		</>
	);
};
