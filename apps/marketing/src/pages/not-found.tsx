import { type Lang, translator } from "../site/language";
import { PAGES } from "../site/links";

export function NotFound({ lang }: { lang: Lang }) {
	const t = translator(lang);
	return (
		<section className="empty wrap">
			<h1>
				{t("We can’t find that page.", "Diese Seite gibt es nicht.")}{" "}
				<span>{t("It may have moved.", "Vielleicht ist sie umgezogen.")}</span>
			</h1>
			<p>
				{t(
					"Try searching the docs for what you need.",
					"In der Dokumentation kannst du nach dem suchen, was du brauchst.",
				)}
			</p>
			<div className="buttons">
				<a className="button primary" href={PAGES.home[lang]}>
					{t("Back to home", "Zur Startseite")}
				</a>
				<a className="button" href={`${PAGES.docs[lang]}#search`}>
					{t("Search the docs", "In der Dokumentation suchen")}
				</a>
			</div>
		</section>
	);
}
