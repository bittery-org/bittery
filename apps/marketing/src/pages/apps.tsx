import { DESKTOP_DOWNLOADS } from "@bittery/shared/releases";
import { excerpt } from "../site/excerpts";
import { Icon, Mark } from "../site/icons";
import { type Lang, translator } from "../site/language";
import { guidePath, PAGES, STORES } from "../site/links";
import { FieldMark } from "../site/pictures";
import { Terms } from "../site/terms";

export function Apps({ lang }: { lang: Lang }) {
	const t = translator(lang);
	return (
		<>
			<section className="intro apps-intro wrap">
				<div>
					<h1>
						{t("Every device.", "Für jedes Gerät.")}{" "}
						<span>{t("Your server.", "Mit deinem Server.")}</span>
					</h1>
					<p>
						{t(
							"You’ll find the same vaults on all your devices. Once they’re on a device, you can open them offline.",
							"Auf jedem Gerät findest du dieselben Tresore. Sobald sie geladen sind, kannst du sie auch ohne Internet öffnen.",
						)}
					</p>
				</div>
				<div className="match" id="match">
					<p className="match-label" id="match-label">
						{t("Get started", "Für den Anfang")}
					</p>
					<a className="button primary" id="match-button" href="#web">
						<span>{t("Open in browser", "Im Browser öffnen")}</span>
					</a>
					<p className="match-note" id="match-note">
						{t("No installation needed.", "Da musst du nichts installieren.")}
					</p>
				</div>
			</section>
			<nav className="jump-bar wrap" aria-label="Apps">
				<a href="#web">Web</a>
				<a href="#desktop">Desktop</a>
				<a href="#browser">{t("Browser extension", "Browser-Erweiterung")}</a>
				<a href="#iphone">iPhone</a>
				<a href="#android">Android</a>
			</nav>
			<section className="wrap signin" aria-labelledby="sign-in-title">
				<h2 id="sign-in-title">
					{t("Start with a server", "Du brauchst zuerst einen Server")}
				</h2>
				<ul className="columns">
					<li>
						<b>{t("Full server address.", "Seine ganze Adresse.")}</b>{" "}
						{t(
							"Find it in your invitation or on your Emergency Kit. Include everything after the #. You’ll need that part to get in.",
							"Sie steht in deiner Einladung und auf deinem Notfall-Kit. Nimm auch den Teil hinter dem # mit, ohne ihn kommst du nicht hinein.",
						)}
					</li>
					<li>
						<b>{t("Sign-in details.", "Deine Zugangsdaten.")}</b>{" "}
						<Terms>
							{t(
								"To sign in for the first time, enter your email address, Secret Key, and master password. You can also connect the extension to the desktop app. After that, you can unlock Bittery with your master password.",
								"Beim ersten Anmelden brauchst du E-Mail-Adresse, Secret Key und Master-Passwort. Die Erweiterung kannst du auch mit der Desktop-App verbinden. Danach genügt zum Entsperren das Master-Passwort.",
							)}
						</Terms>
					</li>
					<li>
						<b>{t("Need a server?", "Noch keinen Server?")}</b>{" "}
						{t(
							"Run Bittery on your own computer or choose a hosting provider.",
							"Betreibe Bittery auf deinem Rechner oder wähle einen Hosting-Anbieter.",
						)}{" "}
						<a href={`${PAGES.home[lang]}#setup`}>
							{t("Set up a server", "Server einrichten")}
						</a>
					</li>
				</ul>
			</section>
			<section className="section" id="web">
				<h2 className="wrap">
					{"Web. "}
					<span>
						{t(
							"Open your server in a browser.",
							"Öffne deinen Server im Browser, und du bist da.",
						)}
					</span>
				</h2>
				<div className="frame">
					<div
						className="apps-web"
						role="img"
						aria-label={t(
							"Bittery at passwords.brandt.example asks where to import 128 items from 3 vaults.",
							"Bittery im Browser unter der Adresse passwort.brandt.example. Ein Import zeigt 128 Einträge aus 3 Tresoren und fragt, wohin sie sollen.",
						)}
					>
						<div className="erw">
							<div className="bar0" aria-hidden="true">
								<span className="lights">
									<i />
									<i />
									<i />
								</span>
								<div className="omni">
									<Icon name="lock" />
									<span>
										<b>
											{t("passwords.brandt.example", "passwort.brandt.example")}
										</b>
									</span>
								</div>
							</div>
						</div>
						<div className="excerpt" inert>
							<div className="app staged" {...excerpt("import-found", lang)} />
						</div>
					</div>
				</div>
				<p className="below wrap">
					{t(
						"Create your account, import your passwords from another app, and invite others.",
						"Hier legst du dein Konto an, holst deine Passwörter aus einem anderen Programm und lädst andere ein.",
					)}{" "}
					<a href={guidePath(lang, "getting-started/create-account")}>
						{t("Sign up", "Konto anlegen")}
					</a>
				</p>
			</section>
			<section className="section" id="desktop">
				<div className="wrap apps-desktop">
					<div className="apps-text">
						<h2>
							{"Desktop. "}
							<span>
								{t("Unlock with Touch ID.", "Mit dem Finger entsperren.")}
							</span>
						</h2>
						<p>
							{t(
								"Bittery opens in its own window and supports Touch ID on Mac. When you copy a password, the app clears it from the clipboard after 30 seconds.",
								"Ein eigenes Fenster für Bittery, mit Touch ID am Mac. Kopierte Passwörter löscht die App nach 30 Sekunden aus der Zwischenablage.",
							)}
						</p>
						<ul className="downloads">
							<li id="mac">
								<div>
									<b>macOS</b>
									<span>
										{t(
											"For Macs with Apple silicon",
											"Für Macs mit Apple-Chip",
										)}
									</span>
								</div>
								<a
									className="button"
									href={DESKTOP_DOWNLOADS.macos.url}
									aria-label={t(
										"Download Bittery for macOS",
										"Bittery für macOS laden",
									)}
								>
									<Icon name="download" />
									{t("Download", "Laden")}
								</a>
							</li>
							<li id="windows">
								<div>
									<b>Windows</b>
									<span>
										{t(
											"Installer for 64-bit Windows",
											"Installer für 64-Bit-Windows",
										)}
									</span>
								</div>
								<a
									className="button"
									href={DESKTOP_DOWNLOADS.windows.url}
									aria-label={t(
										"Download Bittery for Windows",
										"Bittery für Windows laden",
									)}
								>
									<Icon name="download" />
									{t("Download", "Laden")}
								</a>
							</li>
							<li id="linux">
								<div>
									<b>Linux</b>
									<span>
										{t("AppImage or", "AppImage, oder als")}{" "}
										<a href={DESKTOP_DOWNLOADS.linuxDeb.url}>.deb</a>
									</span>
								</div>
								<a
									className="button"
									href={DESKTOP_DOWNLOADS.linuxAppImage.url}
									aria-label={t(
										"Download Bittery for Linux",
										"Bittery für Linux laden",
									)}
								>
									<Icon name="download" />
									{t("Download", "Laden")}
								</a>
							</li>
						</ul>
					</div>
					<div
						className="apps-window"
						role="img"
						aria-label={t(
							"The locked desktop app greets Lena and asks her to use her fingerprint or enter her master password.",
							"Die Desktop-App ist gesperrt: Hallo, Lena. Leg den Finger auf oder tipp dein Master-Passwort.",
						)}
					>
						<span className="window-lights">
							<i />
							<i />
							<i />
						</span>
						<div className="excerpt" inert>
							<div className="app desk" {...excerpt("locked", lang)} />
						</div>
					</div>
				</div>
			</section>
			<section className="section" id="browser">
				<h2 className="wrap">
					{t("Browser extension.", "Browser-Erweiterung.")}{" "}
					<span>
						{t(
							"Fill in passwords and create new ones.",
							"Füllt aus und denkt sich neue Passwörter aus.",
						)}
					</span>
				</h2>
				<div className="frame apps-extension card">
					<div className="apps-text">
						<p>
							{t(
								"Pick your account to sign in. When you sign up, Bittery suggests a strong password and saves it for you.",
								"Beim Anmelden wählst du dein Konto. Bei einem neuen schlägt Bittery ein starkes Passwort vor und merkt es sich.",
							)}
						</p>
						<div className="buttons">
							{STORES.chrome ? (
								<a className="button primary" href={STORES.chrome}>
									{t("Chrome Web Store", "Zum Chrome Web Store")}
									<Icon name="arrow-up-right" />
								</a>
							) : (
								<a
									className="button primary"
									href={DESKTOP_DOWNLOADS.extension.url}
								>
									<Icon name="download" />
									{t("Download ZIP file", "ZIP-Datei laden")}
								</a>
							)}
						</div>
						<p className="fine-print">
							{t(
								"For Chrome, Edge, and Brave based on Chromium 127 or later.",
								"Für Chrome, Edge und Brave ab Chromium 127.",
							)}{" "}
							{STORES.chrome && (
								<>
									{t("Also available as a", "Es gibt sie auch als")}{" "}
									<a href={DESKTOP_DOWNLOADS.extension.url}>
										<Terms>{t("ZIP file", "ZIP-Datei")}</Terms>
									</a>
									{". "}
								</>
							)}
							<a href={guidePath(lang, "getting-started/install-extension")}>
								{t("How to install it", "So installierst du sie")}
							</a>
						</p>
					</div>
					<div
						className="erw apps-signup"
						role="img"
						aria-label={t(
							"A sign-up form with Bittery’s “Use a strong password” suggestion below the password field.",
							"Eine Website, auf der man ein Konto anlegt. Unter dem Feld Passwort schlägt Bittery vor: Starkes Passwort benutzen.",
						)}
					>
						<div className="bar0" aria-hidden="true">
							<div className="omni">
								<Icon name="lock" />
								<span>
									<b>radrunde.example</b> {t("/join", "/mitmachen")}
								</span>
							</div>
							<span className="i-ext">
								<span className="ext">
									<Mark />
								</span>
							</span>
						</div>
						<div className="website" aria-hidden="true" inert>
							<div className="website-card">
								<div className="website-name">
									<img
										src="/logos/radrunde.svg"
										alt=""
										width="28"
										height="28"
									/>
									Radrunde
								</div>
								<span className="website-label">
									<Terms>{t("Email address", "E-Mail-Adresse")}</Terms>
								</span>
								<div className="website-field calm">
									<span className="value">lena@brandt.example</span>
								</div>
								<span className="website-label">
									{t("New password", "Neues Passwort")}
								</span>
								<div className="website-field">
									<FieldMark />
								</div>
								<div
									className="i-lay"
									{...excerpt("strong-password-list", lang)}
								/>
							</div>
						</div>
					</div>
				</div>
			</section>
			<div className="section phones frame">
				<section className="card" id="iphone">
					<div className="card-text">
						<h2>iPhone.</h2>{" "}
						<p>
							{t(
								"Unlock with Face ID. Fill in passwords in Safari and other apps.",
								"Entsperren mit Face ID, ausfüllen in Safari und in anderen Apps.",
							)}
						</p>
					</div>
					{STORES.ios && (
						<a className="button" href={STORES.ios}>
							{t("Download on the App Store", "Im App Store laden")}
							<Icon name="arrow-up-right" />
						</a>
					)}
					<div
						className="phone-frame phone-iphone"
						role="img"
						aria-label={t(
							"Bittery on iPhone shows 11 items in the Family vault.",
							"Bittery auf dem iPhone: der Tresor Familie mit elf Einträgen.",
						)}
						inert
					>
						<div className="device-screen">
							<div className="device-clock">
								<span>10:24</span>
							</div>
							<div className="excerpt">
								<div className="app" {...excerpt("phone-family", lang)} />
							</div>
						</div>
					</div>
				</section>
				<section className="card" id="android">
					<div className="card-text">
						<h2>Android.</h2>{" "}
						<p>
							{t(
								"Unlock with your fingerprint. Fill in passwords in your browser and other apps.",
								"Entsperren mit dem Finger, ausfüllen im Browser und in anderen Apps.",
							)}
						</p>
					</div>
					{STORES.android && (
						<a className="button" href={STORES.android}>
							{t("Get it on Google Play", "Bei Google Play laden")}
							<Icon name="arrow-up-right" />
						</a>
					)}
					<div
						className="phone-frame phone-android"
						role="img"
						aria-label={t(
							"Bittery on Android shows a Visa card with its number, expiration date, and security code.",
							"Bittery auf Android: die Karte Visa mit Nummer, Ablaufdatum und Prüfnummer.",
						)}
						inert
					>
						<div className="device-screen">
							<div className="device-clock">
								<span>10:24</span>
							</div>
							<div className="excerpt">
								<div className="app" {...excerpt("phone-card", lang)} />
							</div>
						</div>
					</div>
				</section>
			</div>
		</>
	);
}
