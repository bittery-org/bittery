import { excerpt } from "../site/excerpts";
import { GuideGroups, GuideIndex } from "../site/guides";
import { Icon } from "../site/icons";
import { type Lang, translator } from "../site/language";
import { guidePath } from "../site/links";

export function Docs({ lang }: { lang: Lang }) {
	const t = translator(lang);
	return (
		<>
			<section className="intro docs-intro wrap">
				<h1>{t("Docs", "Dokumentation")}</h1>
				<search>
					<form className="search" id="search" action="#search">
						<Icon name="search" />
						<input
							type="search"
							id="query"
							autoComplete="off"
							spellCheck={false}
							placeholder={t(
								"What do you need help with?",
								"Wobei brauchst du Hilfe?",
							)}
							aria-label={t("Search the guides", "Anleitungen durchsuchen")}
							aria-controls="results"
						/>
						<kbd>/</kbd>
					</form>
				</search>
			</section>
			<div className="wrap" id="results" aria-live="polite" hidden />
			<div id="guide-groups">
				<section
					className="frame bento tasks"
					aria-label={t("Common tasks", "Häufige Aufgaben")}
				>
					<article className="card">
						<div className="card-text">
							<h2>
								<a href={guidePath(lang, "self-hosting/one-container")}>
									{t("Set up a server.", "Server einrichten.")}
								</a>
							</h2>{" "}
							<p>
								{t(
									"After 0.6.0, one command starts a container and shows the pairing code. Version 0.6.0 installs Docker Compose.",
									"Nach 0.6.0 startet ein Befehl den Container und zeigt den QR-Code. Version 0.6.0 richtet Docker Compose ein.",
								)}
							</p>
						</div>
						<div className="picture task-command" aria-hidden="true">
							<code>
								{"curl -fsSL "}
								<wbr />
								<span>https://github.com</span>
								<wbr />
								<span>/bittery-org/bittery/releases</span>
								<wbr />
								<span>/latest/download/install.sh</span>
								{" | bash"}
							</code>
						</div>
					</article>
					<article className="card">
						<div className="card-text">
							<h2>
								<a href={guidePath(lang, "getting-started/import-passwords")}>
									{t("Import passwords.", "Passwörter importieren.")}
								</a>
							</h2>{" "}
							<p>
								{t(
									"From 1Password, Bitwarden, KeePassXC, Chrome, or Firefox.",
									"Aus 1Password, Bitwarden, KeePassXC, Chrome oder Firefox.",
								)}
							</p>
						</div>
						<div className="picture task-import" aria-hidden="true">
							<div className="excerpt" inert>
								<div className="app" {...excerpt("import-found", lang)} />
							</div>
						</div>
					</article>
					<article className="card">
						<div className="card-text">
							<h2>
								<a href={guidePath(lang, "getting-started/install-extension")}>
									{t("Install the extension.", "Erweiterung installieren.")}
								</a>
							</h2>{" "}
							<p>
								{t(
									"Let Bittery fill in your logins.",
									"Damit sich deine Logins von selbst ausfüllen.",
								)}
							</p>
						</div>
						<div className="picture task-list" aria-hidden="true">
							<div className="erw" inert>
								<div className="i-lay">
									<div className="ls" {...excerpt("fill-in-list", lang)} />
								</div>
							</div>
						</div>
					</article>
				</section>
				<div className="guide-groups wrap">
					<GuideGroups lang={lang} />
				</div>
			</div>
			<GuideIndex lang={lang} />
		</>
	);
}
