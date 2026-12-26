import { ROWS } from "../site/ciphers";
import { excerpt } from "../site/excerpts";
import { AppIcon, GitHubIcon, Icon, Mark } from "../site/icons";
import { type Lang, translator } from "../site/language";
import { GITHUB, guidePath, PAGES } from "../site/links";
import {
	Cipher,
	FieldMark,
	Logo,
	Passphrase,
	Pointer,
	Thief,
	Wall,
	Wheel,
} from "../site/pictures";

export function Home({ lang }: { lang: Lang }) {
	const t = translator(lang);
	return (
		<>
			<script
				// biome-ignore lint/security/noDangerouslySetInnerHtml: before the first picture, so nothing jumps
				dangerouslySetInnerHTML={{
					__html: 'document.documentElement.classList.add("animated")',
				}}
			/>
			<section className="opening" id="top">
				<div className="opening-text wrap">
					<h1>
						{t("Your passwords.", "Deine Passwörter.")}{" "}
						<span>{t("Your server.", "Dein Server.")}</span>
					</h1>
					<div className="opening-side">
						<p>
							{t("An open-source ", "Der Open-Source-")}
							<wbr />
							<span className="nowrap">
								{t("password manager", "Passwort-Manager")}
							</span>
							{t(
								" you host yourself. Use it on your own, with family, or with your team.",
								", den du selbst betreibst. Allein, mit der Familie oder im Team.",
							)}
						</p>
						<div className="buttons">
							<a className="button primary" href="#setup">
								{t("Set up a server", "Server einrichten")}
							</a>
							<a className="button" href={GITHUB}>
								<GitHubIcon />
								GitHub
							</a>
						</div>
					</div>
				</div>
				<div className="frame">
					<div
						className="opening-stage film"
						id="opening-stage"
						role="img"
						aria-label={t(
							"Someone searches for “wo” in Bittery, opens Wolkenkiste, and copies the password. A one-time code counts down below.",
							"Die Bittery-App. Jemand sucht nach „wo“, öffnet den Eintrag Wolkenkiste und kopiert das Passwort. Darunter läuft der Einmalcode.",
						)}
					>
						<div className="tilt">
							<div className="world">
								<div className="scaled" inert>
									<div className="film-window">
										<div className="excerpt size-l">
											<div
												className="app"
												{...excerpt("opening-desktop", lang)}
											/>
										</div>
										<div className="excerpt size-m">
											<div
												className="app"
												{...excerpt("opening-tablet", lang)}
											/>
										</div>
										<div className="excerpt size-s">
											<div
												className="app"
												{...excerpt("opening-phone", lang)}
											/>
										</div>
										<Pointer />
									</div>
								</div>
							</div>
						</div>
					</div>
				</div>
			</section>
			<section className="section part-signin" id="sign-in">
				<h2 className="wrap">
					{t("Sign in without typing.", "Anmelden, ohne zu tippen.")}{" "}
					<span>
						{t(
							"Pick an account. Bittery fills in the rest.",
							"Du wählst dein Konto, Bittery füllt den Rest aus.",
						)}
					</span>
				</h2>
				<div className="frame">
					<div
						className="erw film signin"
						id="signin-stage"
						role="img"
						aria-label={t(
							"Bittery offers three logins below the sign-in field. Once you choose one, Bittery fills in your email address, password, and one-time code.",
							"Eine Anmeldeseite im Browser. Unter dem Feld bietet Bittery drei Logins an. Nach der Wahl füllt es E-Mail-Adresse, Passwort und Einmalcode aus.",
						)}
					>
						<div className="tilt">
							<div className="world">
								<div className="scaled" aria-hidden="true" inert>
									<div className="film-window">
										<div className="bar0">
											<span className="lights">
												<i />
												<i />
												<i />
											</span>
											<div className="omni">
												<Icon name="lock" />
												<span>
													<b>wolkenkiste.example</b>{" "}
													<span id="path">/login</span>
												</span>
											</div>
											<span className="i-ext">
												<span className="ext">
													<Mark />
													<span className="n">3</span>
												</span>
											</span>
										</div>
										<div className="website">
											<div className="website-card page3">
												<div className="website-name">
													<img
														src="/logos/wolkenkiste.svg"
														alt=""
														width="28"
														height="28"
													/>
													Wolkenkiste
												</div>
												<span className="website-label">
													{t("Six-digit code", "Code aus sechs Ziffern")}
												</span>
												<div className="website-field">
													<span className="value code-digits">704 962</span>
													<FieldMark />
												</div>
												<div className="website-end">
													<span>
														{t("Trouble signing in?", "Hilfe beim Anmelden")}
													</span>
													<b>{t("Continue", "Weiter")}</b>
												</div>
												<i className="shade" />
											</div>
											<div className="website-card page2">
												<div className="website-name">
													<img
														src="/logos/wolkenkiste.svg"
														alt=""
														width="28"
														height="28"
													/>
													Wolkenkiste
												</div>
												<span className="website-label">
													{t("Password", "Passwort")}
												</span>
												<div className="website-field">
													<span className="value masked">
														<i />
														<i />
														<i />
														<i />
														<i />
														<i />
														<i />
														<i />
														<i />
														<i />
														<i />
														<i />
													</span>
													<FieldMark />
												</div>
												<div className="website-end">
													<span>
														{t("Trouble signing in?", "Hilfe beim Anmelden")}
													</span>
													<b>{t("Continue", "Weiter")}</b>
												</div>
												<i className="shade" />
											</div>
											<div className="website-card page1">
												<div className="website-name">
													<img
														src="/logos/wolkenkiste.svg"
														alt=""
														width="28"
														height="28"
													/>
													Wolkenkiste
												</div>
												<span className="website-label">
													{t("Email address", "E-Mail-Adresse")}
												</span>
												<div className="website-field">
													<span className="value">lena@brandt.example</span>
													<FieldMark />
												</div>
												<div className="website-end">
													<span>
														{t("Trouble signing in?", "Hilfe beim Anmelden")}
													</span>
													<b>{t("Continue", "Weiter")}</b>
												</div>
												<i className="shade" />
											</div>
											<div className="website-inside">
												<header>
													<img
														src="/logos/wolkenkiste.svg"
														alt=""
														width="28"
														height="28"
													/>
													<b>Wolkenkiste</b>
													<span>lena@brandt.example</span>
												</header>
												<h4>{t("Files", "Dateien")}</h4>
												<ul>
													<li>
														<i />
														<b>{t("Photos", "Fotos")}</b>
														<small>{t("today", "heute")}</small>
													</li>
													<li>
														<i />
														<b>{t("Invoices 2026", "Rechnungen 2026")}</b>
														<small>{t("yesterday", "gestern")}</small>
													</li>
													<li>
														<i />
														<b>{t("Contracts", "Verträge")}</b>
														<small>{t("Dec 18", "18.12.")}</small>
													</li>
													<li>
														<i />
														<b>{t("Moving", "Umzug")}</b>
														<small>{t("Dec 2", "02.12.")}</small>
													</li>
												</ul>
											</div>
											<div className="choices">
												<div className="i-lay">
													<div
														className="ls"
														{...excerpt("fill-in-list", lang)}
													/>
												</div>
											</div>
										</div>
										<div className="app arrival">
											<Logo name="wolkenkiste" />
											<b>Wolkenkiste</b>
											<span>lena@brandt.example</span>
										</div>
										<Pointer />
									</div>
								</div>
							</div>
						</div>
					</div>
				</div>
				<ul className="columns wrap">
					<li>
						<b>{t("Only on the right site.", "Nur auf der echten Seite.")}</b>{" "}
						{t(
							"Bittery checks the address and warns you about look-alike sites.",
							"Bittery prüft die Adresse und warnt dich vor nachgemachten Seiten.",
						)}
					</li>
					<li className="wide-only">
						<b>{t("Password and code.", "Passwort und Code.")}</b>{" "}
						{t(
							"Bittery fills in each one as the site asks for it.",
							"Beides kommt auf den nächsten Seiten von selbst.",
						)}
					</li>
					<li>
						<b>Passkeys.</b>{" "}
						{t(
							"Keep them in the same vault and sign in to websites without a password.",
							"Sie liegen im selben Tresor. Damit meldest du dich auf Websites ganz ohne Passwort an.",
						)}
					</li>
				</ul>
			</section>
			<section className="section" id="find">
				<h2 className="wrap">
					{t("Find any password.", "Finden statt merken.")}{" "}
					<span>
						{t(
							"Let Bittery generate the next one.",
							"Neue Passwörter denkt Bittery sich aus.",
						)}
					</span>
				</h2>
				<div className="frame bento find-grid">
					<article className="card card-search">
						<div className="card-text">
							<h3>{t("Search.", "Suchen.")}</h3>{" "}
							<p>
								{t(
									"Type two letters to search all your vaults at once.",
									"Zwei Buchstaben genügen, über alle Tresore hinweg.",
								)}
							</p>
						</div>
						<div
							className="picture"
							role="img"
							aria-label={t(
								"A search for “st” finds Stripe, Steam, Strava, Wolkenkiste, and more. Each result shows which vault it’s in.",
								"Die Suche nach „st“ findet Stripe, Steam, Strava, Wolkenkiste und weitere Einträge, jeweils mit ihrem Tresor.",
							)}
						>
							<div className="film searching" id="search-stage">
								<div className="tilt">
									<div className="world">
										<div className="scaled" inert>
											<div className="film-window">
												<div
													className="app search-app"
													{...excerpt("search", lang)}
												/>
												<div
													className="app drawers"
													{...excerpt("drawers", lang)}
												/>
											</div>
										</div>
									</div>
								</div>
							</div>
						</div>
					</article>
					<article className="card card-words">
						<div className="card-text">
							<h3>{t("Passphrases.", "Passwörter aus Wörtern.")}</h3>{" "}
							<p>
								{t(
									"Easy to type and hard to guess.",
									"Leicht abzutippen und schwer zu erraten.",
								)}
							</p>
						</div>
						<div className="picture">
							<div className="erw generator">
								<div className="well made">
									<p className="secret" id="password" aria-live="polite">
										<Passphrase lang={lang} />
									</p>
									<button
										type="button"
										className="renew"
										id="renew"
										aria-label={t("New password", "Neues Passwort")}
									>
										<Icon name="refresh-cw" />
									</button>
								</div>
								<label className="set0">
									<span>{t("Words", "Wörter")}</span>
									<input
										type="range"
										className="range"
										id="word-count"
										min="3"
										max="8"
										defaultValue="5"
										style={{ "--p": "40%" }}
									/>
									<b id="word-count-value" aria-hidden="true">
										5
									</b>
								</label>
							</div>
						</div>
					</article>
					<article className="card card-code">
						<div className="card-text">
							<h3>{t("Codes.", "Einmalcodes.")}</h3>{" "}
							<p>
								{t(
									"Bittery keeps one-time codes with your logins. No extra app needed.",
									"Sie liegen beim Login. Du brauchst keine zweite App.",
								)}
							</p>
						</div>
						<div
							className="picture"
							role="img"
							aria-label={t(
								"The Stripe item shows the current one-time code and a Copy button.",
								"Der Eintrag Stripe mit dem Einmalcode, der gerade gilt, und dem Knopf Kopieren.",
							)}
						>
							<div className="excerpt" inert>
								<div
									className="app"
									id="code"
									{...excerpt("one-time-code", lang)}
								/>
							</div>
						</div>
					</article>
				</div>
			</section>
			<section className="section" id="devices">
				<h2 className="wrap">
					{t("Your vaults everywhere.", "Überall dieselben Tresore.")}{" "}
					<span>
						{t("Web, desktop,", "Web, Desktop,")}{" "}
						<b className="nowrap">
							{t("browser extension,", "Browser-Erweiterung,")}
						</b>{" "}
						<b className="nowrap">
							{t("iPhone, and Android.", "iPhone und Android.")}
						</b>
					</span>
				</h2>
				<div className="frame">
					<div
						className="devices film"
						id="devices-stage"
						role="img"
						aria-label={t(
							"Bittery on three devices. The desktop app shows eight items in the Team vault. The phone shows the Wolkenkiste item. The browser extension offers three logins for the current site.",
							"Bittery auf drei Geräten. Am Rechner der Tresor Team mit acht Einträgen, am Telefon der offene Eintrag Wolkenkiste, im Browser das Fenster der Erweiterung mit drei Logins für diese Seite.",
						)}
					>
						<div className="tilt">
							<div className="world">
								<div className="scaled" aria-hidden="true" inert>
									<div className="film-window">
										<div className="device-window device-desktop">
											<span className="lights">
												<i />
												<i />
												<i />
											</span>
											<div className="excerpt">
												<div
													className="app desk"
													{...excerpt("device-desktop", lang)}
												/>
											</div>
										</div>
										<div className="device-window device-browser">
											<div className="erw">
												<div className="bar0">
													<div className="omni">
														<Icon name="lock" />
														<span>
															<b>wolkenkiste.example</b>
															<span className="device-path">{" /login"}</span>
														</span>
													</div>
													<span className="i-ext">
														<span className="ext">
															<Mark />
															<span className="n">3</span>
														</span>
													</span>
												</div>
												<div className="website" />
												<div
													style={{ display: "contents" }}
													{...excerpt("device-browser", lang)}
												/>
											</div>
										</div>
										<div className="device-phone">
											<div className="device-screen">
												<div className="device-clock">
													<span>10:24</span>
												</div>
												<div className="device-inner">
													<div className="excerpt device-list">
														<div
															className="app"
															{...excerpt("device-list", lang)}
														/>
													</div>
													<div className="excerpt device-card">
														<div
															className="app"
															{...excerpt("device-phone", lang)}
														/>
													</div>
												</div>
											</div>
										</div>
										<div className="app flying-item">
											<Logo name="wolkenkiste" />
											<span>
												<b>Wolkenkiste</b>
												<small>team@brandt.example</small>
											</span>
											<em>
												<span className="vm" style={{ "--v": "var(--v-blue)" }}>
													<Icon name="users" />
												</span>
												Team
											</em>
										</div>
										<svg
											className="spark"
											aria-hidden="true"
											viewBox="0 0 24 24"
										>
											<use href="#i-star" />
										</svg>
										<Pointer />
									</div>
								</div>
							</div>
						</div>
					</div>
				</div>
				<p className="more-link wrap">
					<a href={PAGES.apps[lang]}>
						{t("See all apps", "Alle Apps ansehen")}
						<Icon name="arrow-right" />
					</a>
				</p>
			</section>
			<section className="section part-encryption" id="encryption">
				<h2 className="wrap">
					{t(
						"A stolen database opens nothing.",
						"Eine gestohlene Datenbank öffnet nichts.",
					)}{" "}
					<span>
						{t(
							"Encryption happens on your device.",
							"Verschlüsselt wird auf deinem Gerät.",
						)}
					</span>
				</h2>
				<div
					className="film encryption wrap"
					id="diagram"
					role="img"
					aria-label={t(
						"On the left, lines lead from Google, Wolkenkiste, and Figma on your device through the Bittery logo to your server. Only encrypted text reaches the server. Someone steals a copy of the database and opens an item. All they see is unreadable text.",
						"Links auf deinem Gerät die Einträge Google, Wolkenkiste und Figma. Feine Linien führen zum Zeichen von Bittery und weiter zu deinem Server. Dort liegen nur verschlüsselte Zeichenfolgen. Jemand Unbekanntes stiehlt die Datenbank, öffnet einen Eintrag und sieht nur Zeichenfolgen.",
					)}
				>
					<div className="tilt">
						<div className="world">
							<div className="scaled" aria-hidden="true" inert>
								<div className="film-window">
									<div className="diagram">
										<div className="diagram-source">
											<span className="diagram-name">
												{t("Your device", "Dein Gerät")}
											</span>
											<div className="diagram-row">
												<span className="app">
													<Logo name="google" />
												</span>
												<b>Google</b>
												<span className="plain">
													<b>W</b>
													<b>d</b>
													<b>4</b>
													<b>!</b>
													<b>h</b>
													<b>N</b>
													<b>z</b>
													<b>8</b>
													<b>-</b>
													<b>q</b>
													<b>R</b>
													<b>t</b>
													<b>6</b>
												</span>
												<span className="masked">
													<i />
													<i />
													<i />
													<i />
													<i />
													<i />
													<i />
													<i />
													<i />
												</span>
											</div>
											<div className="diagram-row active">
												<span className="app">
													<Logo name="wolkenkiste" />
												</span>
												<b>Wolkenkiste</b>
												<span className="plain">
													<b>Y</b>
													<b>b</b>
													<b>4</b>
													<b>!</b>
													<b>n</b>
													<b>W</b>
													<b>s</b>
													<b>7</b>
													<b>-</b>
													<b>d</b>
													<b>K</b>
													<b>t</b>
													<b>2</b>
												</span>
												<span className="masked">
													<i />
													<i />
													<i />
													<i />
													<i />
													<i />
													<i />
													<i />
													<i />
												</span>
											</div>
											<div className="diagram-row">
												<span className="app">
													<Logo name="figma" />
												</span>
												<b>Figma</b>
												<span className="plain">
													<b>Z</b>
													<b>t</b>
													<b>2</b>
													<b>-</b>
													<b>v</b>
													<b>K</b>
													<b>q</b>
													<b>9</b>
													<b>!</b>
													<b>b</b>
													<b>R</b>
													<b>s</b>
													<b>4</b>
												</span>
												<span className="masked">
													<i />
													<i />
													<i />
													<i />
													<i />
													<i />
													<i />
													<i />
													<i />
												</span>
											</div>
										</div>
										<div className="diagram-lines">
											<svg
												aria-hidden="true"
												viewBox="0 0 160 144"
												preserveAspectRatio="none"
											>
												<path d="M0 0H40C84 0 80 72 124 72M0 72H160M0 144H40C84 144 80 72 124 72" />
											</svg>
											<i />
										</div>
										<div className="diagram-seal">
											<AppIcon />
										</div>
										<div className="diagram-lines diagram-out">
											<svg
												aria-hidden="true"
												viewBox="0 0 160 144"
												preserveAspectRatio="none"
											>
												<path d="M0 0H40C84 0 80 72 124 72M0 72H160M0 144H40C84 144 80 72 124 72" />
											</svg>
											<i />
										</div>
										<div className="diagram-target">
											<span className="diagram-name">
												{t("Your server", "Dein Server")}
											</span>
											<div className="diagram-row">
												<code>
													<Cipher text={ROWS.google} length={30} />
												</code>
											</div>
											<div className="diagram-row active">
												<code>
													<Cipher text={ROWS.wolkenkiste} length={30} />
												</code>
											</div>
											<div className="diagram-row">
												<code>
													<Cipher text={ROWS.figma} length={30} />
												</code>
											</div>
										</div>
									</div>
									<div className="diagram-target stolen-copy">
										<i className="board" />
										<span className="diagram-name">
											{t("Stolen copy", "Gestohlene Kopie")}
										</span>
										<div className="diagram-row">
											<code>
												<Cipher text={ROWS.google} length={30} />
											</code>
										</div>
										<div className="diagram-row active">
											<code>
												<Cipher text={ROWS.wolkenkiste} length={30} />
											</code>
										</div>
										<div className="diagram-row">
											<code>
												<Cipher text={ROWS.figma} length={30} />
											</code>
										</div>
										<div className="wall">
											<i className="upper" />
											<i className="lower" />
											<Wall rows={Object.values(ROWS)} />
										</div>
									</div>
									<Thief lang={lang} />
								</div>
							</div>
						</div>
					</div>
				</div>
				<p className="more-link wrap centered">
					<a href={PAGES.security[lang]}>
						{t("More about security", "Mehr zur Sicherheit")}
						<Icon name="arrow-right" />
					</a>
				</p>
			</section>
			<section className="section" id="recovery">
				<h2 className="wrap">
					{t("When things go wrong.", "Für den Fall, dass etwas schiefgeht.")}{" "}
					<span>
						{t("Bittery thought ahead.", "Daran hat Bittery schon gedacht.")}
					</span>
				</h2>
				<div className="frame bento recovery-grid">
					<article className="card card-kit">
						<div className="card-text">
							<h3>{t("Recovery.", "Notfall-Kit.")}</h3>{" "}
							<p>
								{t(
									"Keep your Emergency Kit somewhere safe in case you forget your master password.",
									"Das Blatt für den Tag, an dem du dein Master-Passwort vergisst.",
								)}
							</p>
						</div>
						<div
							className="picture"
							role="img"
							aria-label={t(
								"The Emergency Kit is a sheet with your full server address, Secret Key, Recovery Key, and a code to scan.",
								"Das Notfall-Kit: ein weißes Blatt mit der ganzen Adresse des Servers, Secret Key, Recovery Key und einem Code zum Scannen.",
							)}
						>
							<div className="app" inert {...excerpt("kit", lang)} />
						</div>
					</article>
					<article className="card card-address">
						<div className="card-text">
							<h3>{t("Secret address.", "Geheime Adresse.")}</h3>{" "}
							<p>
								{t(
									"You need the full address to reach the sign-in page.",
									"Wer sie nicht kennt, kommt nicht bis zur Anmeldung.",
								)}
							</p>
						</div>
						<div
							className="picture"
							id="address"
							role="img"
							aria-label={t(
								"The access check reads “Closed from here.” Below it, the full server address has the secret part after the # highlighted.",
								"Die Prüfung meldet: Von hier aus zu. Darunter die ganze Adresse des Servers, der geheime Teil hinter der Raute ist hervorgehoben.",
							)}
						>
							<div className="excerpt" inert>
								<div className="srv" {...excerpt("address", lang)} />
							</div>
						</div>
					</article>
					<article className="card card-leaks wide-only">
						<div className="card-text">
							<h3>{t("Data leaks.", "Datenlecks.")}</h3>{" "}
							<p>
								{t(
									"You can have Bittery check your passwords against known data breaches.",
									"Auf Wunsch gleicht Bittery deine Passwörter mit bekannten Lecks ab.",
								)}
							</p>
						</div>
						<div
							className="picture"
							role="img"
							aria-label={t(
								"Bittery recommends changing two passwords. The Pixelgruft password appeared in a data breach. Kornblume and Radrunde use the same password.",
								"Zwei Passwörter solltest du ändern. Pixelgruft steht in einem Datenleck, Kornblume und Radrunde haben dasselbe Passwort.",
							)}
						>
							<div className="app-window excerpt size-l" inert>
								<div className="app" {...excerpt("leaks", lang)} />
							</div>
							<div className="app-window excerpt size-s" inert>
								<div className="app" {...excerpt("leaks-phone", lang)} />
							</div>
						</div>
					</article>
				</div>
			</section>
			<section className="statement wrap">
				<p>
					{t("There’s no", "Es gibt keine")}{" "}
					<b className="nowrap">{t("Bittery cloud.", "Bittery-Cloud.")}</b>{" "}
					<span>
						{t(
							"Your data lives on the server you choose.",
							"Deine Daten liegen auf dem Server, den du aussuchst.",
						)}
					</span>
				</p>
			</section>
			<section className="section" id="sharing">
				<h2 className="wrap">
					{t("For families and teams.", "Für die Familie und das Team.")}{" "}
					<span>{t("Private stays private.", "Privates bleibt privat.")}</span>
				</h2>
				<div className="wrap">
					<div
						className="wheel"
						id="wheel"
						role="img"
						aria-label={t(
							"Who can see each item? You, Jonas, and Mila can see Netflix in Family. Only you can see PayPal in Private. You and Jonas can see Hetzner in Server. A shared link to Wolkenkiste opens only once.",
							"Einträge und wer sie sieht. Netflix im Tresor Familie sehen du, Jonas und Mila. PayPal im Tresor Privat siehst nur du. Hetzner im Tresor Server sehen du und Jonas. Wolkenkiste ist per Link geteilt, der Link geht nur einmal auf.",
						)}
					>
						<i className="band" />
						<div aria-hidden="true">
							<Wheel lang={lang} />
						</div>
					</div>
				</div>
			</section>
			<section className="section" id="setup">
				<h2 className="wrap">
					{t("Run one command.", "Ein Befehl richtet alles ein.")}{" "}
					<span>
						{t(
							"Answer a few questions and you’re set.",
							"Ein paar Fragen, dann läuft dein Server.",
						)}
					</span>
				</h2>
				<div className="frame">
					<div className="command">
						<code id="command">
							<span>{"curl -fsSL "}</span>
							<wbr />
							<span>https://github.com</span>
							<wbr />
							<span>/bittery-org/bittery/releases</span>
							<wbr />
							<span>/latest/download/install.sh</span>
							<span>{" | bash"}</span>
						</code>
						<button
							type="button"
							className="button primary"
							id="copy"
							data-copy="#command"
						>
							<Icon name="copy" />
							<Icon name="check" className="when-done" />
							<span>{t("Copy", "Kopieren")}</span>
						</button>
					</div>
					<div
						className="film terminal"
						id="terminal"
						role="img"
						aria-label={t(
							"The installer asks for a domain, a database, and a folder. Once Bittery is running, it shows your server address. The last part is secret.",
							"Die Installation im Terminal. Sie fragt nach der Domain, der Datenbank und dem Ordner. Danach läuft Bittery und zeigt die eigene Adresse, deren letzter Teil geheim ist.",
						)}
					>
						<div className="tilt">
							<div className="world">
								<div className="scaled" aria-hidden="true" inert>
									<div className="film-window">
										<div className="term-bar">
											<i />
											<i />
											<i />
											<span>lena@server</span>
										</div>
										<div className="term-lines">
											<span className="term-line" data-wait="0">
												<span className="term-dim">{"$ "}</span>
												<span className="typed term-white">
													curl -fsSL
													https://github.com/bittery-org/bittery/releases/latest/download/install.sh
													| bash
												</span>
											</span>
											<span className="term-line" data-wait="0.35">
												<span className="term-green">[bittery]</span>
												{" Prerequisites OK"}
											</span>
											<span className="term-line" data-wait="0.25">
												{"Enter your domain (e.g. bittery.example.com): "}
												<span className="typed term-white">
													{t(
														"passwords.brandt.example",
														"passwort.brandt.example",
													)}
												</span>
											</span>
											<span className="term-line" data-wait="0.25">
												Database options:
											</span>
											<span className="term-line" data-wait="0.05">
												{
													"  1) Built-in PostgreSQL (recommended for most setups)"
												}
											</span>
											<span className="term-line" data-wait="0.05">
												{"  2) External PostgreSQL (bring your own)"}
											</span>
											<span className="term-line" data-wait="0.05">
												{"Choose [1]: "}
												<span className="typed term-white">1</span>
											</span>
											<span className="term-line" data-wait="0.12">
												{"Install directory [~/bittery]: "}
												<span className="typed term-white">~/bittery</span>
											</span>
											<span className="term-line" data-wait="0.15">
												<span className="term-green">[bittery]</span>
												{" Pulling Docker images..."}
											</span>
											<span className="term-line" data-wait="0.45">
												<span className="term-green">[bittery]</span>
												{" Starting Bittery..."}
											</span>
											<span className="term-line" data-wait="0.35">
												<span className="term-green">[bittery]</span>
												{" Looking whether everything answers..."}
											</span>
											<span className="term-line good" data-wait="0.45">
												Bittery is running!
											</span>
											<span className="term-line" data-wait="0.15">
												Your address. The last part is secret:
											</span>
											<span className="term-line adr" data-wait="0.1">
												<span className="term-violet">
													{t(
														"https://passwords.brandt.example/open#",
														"https://passwort.brandt.example/open#",
													)}
												</span>
												<span className="secret-part">
													k7qm-x2pd-9rtw-h4vz-c3nb
												</span>
											</span>
										</div>
										<i className="caret" />
									</div>
								</div>
							</div>
						</div>
					</div>
					<div className="options">
						<p>
							{t(
								"You’ll need a Linux server with Docker and a domain name.",
								"Du brauchst einen Linux-Server mit Docker und eine Domain.",
							)}
						</p>
						<p>
							{t("Need a server?", "Kein eigener Server?")}{" "}
							<a href={guidePath(lang, "self-hosting/railway")}>
								{t(
									"Set up on Railway in one click",
									"Mit einem Klick bei Railway einrichten",
								)}
								<Icon name="arrow-up-right" />
							</a>
						</p>
					</div>
				</div>
			</section>
			<section className="faq wrap" id="faq">
				<h2>{t("FAQ", "Häufige Fragen")}</h2>
				<div className="faq-list">
					<details>
						<summary>
							<span>{t("Is Bittery free?", "Was kostet Bittery?")}</span>
							<Icon name="plus" />
						</summary>
						<p>
							{t(
								"Yes. Bittery is open source, and everyone gets all the features. You only pay for your server.",
								"Nichts. Bittery ist Open Source, und alle Funktionen sind für alle gleich. Du bezahlst nur deinen Server.",
							)}
						</p>
					</details>
					<details>
						<summary>
							<span>
								{t("Who can see my passwords?", "Kann der Server mitlesen?")}
							</span>
							<Icon name="plus" />
						</summary>
						<p>
							{t(
								"Your server stores your passwords in encrypted form. Only your devices decrypt them. The first time you share a vault with someone, you trust the server to give your app their public key. Compare eight words with them over the phone or in person to check the key.",
								"Er speichert deine Passwörter nur verschlüsselt, entschlüsselt wird auf deinen Geräten. Beim ersten Teilen eines Tresors gibt er deiner App den öffentlichen Schlüssel der anderen Person. Ihr könnt ihn prüfen, indem ihr am Telefon oder persönlich acht Wörter vergleicht.",
							)}
						</p>
					</details>
					<details>
						<summary>
							<span>
								{t("Lost your master password?", "Master-Passwort vergessen?")}
							</span>
							<Icon name="plus" />
						</summary>
						<p>
							{t(
								"Use the Recovery Key on your Emergency Kit and a code sent by email to set a new master password. This only works if your server can send email. Save the new kit. Both keys on the old one stop working.",
								"Nimm den Recovery Key von deinem Notfall-Kit und den Code aus der E-Mail. Damit legst du ein neues Master-Passwort fest. Dein Server muss dafür E-Mails senden können. Sichere das neue Kit. Beide Schlüssel auf dem alten sind danach ungültig.",
							)}
						</p>
					</details>
					<details>
						<summary>
							<span>{t("How do I switch?", "Wie ziehe ich um?")}</span>
							<Icon name="plus" />
						</summary>
						<p>
							{t(
								"Bittery imports files from 1Password, Bitwarden, KeePassXC, Chrome, and Firefox. You can export your data again at any time.",
								"Bittery liest Exporte aus 1Password, Bitwarden, KeePassXC, Chrome und Firefox. Mitnehmen kannst du deine Daten auch wieder: Du exportierst sie, wann du willst.",
							)}
						</p>
					</details>
					<details>
						<summary>
							<span>
								{t("Does it work offline?", "Geht es auch ohne Internet?")}
							</span>
							<Icon name="plus" />
						</summary>
						<p>
							{t(
								"Yes, in the desktop and phone apps and the browser extension. They open the vaults that are already on your device, and your changes sync when you reconnect.",
								"Ja, in den Apps für Rechner und Telefon und in der Browser-Erweiterung. Sie öffnen die Tresore, die schon auf dem Gerät sind. Änderungen kommen nach, sobald die Verbindung wieder steht.",
							)}
						</p>
					</details>
					<details>
						<summary>
							<span>
								{t("Can we share one server?", "Reicht ein Server für alle?")}
							</span>
							<Icon name="plus" />
						</summary>
						<p>
							{t(
								"Yes. One server is enough for your whole family or team. Invite everyone to create their own account.",
								"Ja, für die ganze Familie oder das ganze Team. Du lädst die anderen ein, und jede Person hat ihr eigenes Konto.",
							)}
						</p>
					</details>
				</div>
			</section>
		</>
	);
}
