import { IN_DATABASE, TRIP } from "../site/ciphers";
import { excerpt } from "../site/excerpts";
import { AppIcon, Icon } from "../site/icons";
import { type Lang, translator } from "../site/language";
import { guidePath } from "../site/links";
import { Cipher, Password } from "../site/pictures";
import { Terms } from "../site/terms";

export function Security({ lang }: { lang: Lang }) {
	const t = translator(lang);
	return (
		<>
			<section className="intro wrap">
				<h1>
					{t("What’s protected?", "Was geschützt ist.")}{" "}
					<span>{t("What’s visible?", "Und was nicht.")}</span>
				</h1>
				<p>
					{t(
						"Bittery encrypts your items on your device. Here’s what your server can still see, when you need to trust it, and how to check for yourself.",
						"Bittery verschlüsselt deine Einträge auf deinem Gerät. Hier steht, was dein Server trotzdem sieht, wo du ihm vertraust und wo du alles nachprüfen kannst.",
					)}
				</p>
			</section>
			<section className="section" id="path">
				<h2 className="wrap">
					{t("How a password travels.", "Der Weg eines Passworts.")}{" "}
					<span>
						{t(
							"Encrypted before it leaves your device.",
							"Verschlüsselt, bevor es dein Gerät verlässt.",
						)}
					</span>
				</h2>
				<div
					className="trip wrap"
					id="trip"
					role="img"
					aria-label={t(
						"On the left, you type a password on your computer and Bittery encrypts it. In the middle, your server stores a string of unreadable characters. On the right, Bittery decrypts the password on your phone so you can read it.",
						"Links dein Rechner: Du tippst das Passwort ein, Bittery verschlüsselt es. In der Mitte dein Server: Dort liegt nur eine unlesbare Zeichenfolge. Rechts dein Telefon: Bittery entschlüsselt es, und du liest dasselbe Passwort.",
					)}
				>
					<div className="trip-place" aria-hidden="true">
						<span className="diagram-name">
							{t("Your computer", "Dein Rechner")}
						</span>
						<div className="trip-field app">
							<small>{t("Password", "Passwort")}</small>
							<span className="secret" id="trip-here">
								<Password text={TRIP[0].password} />
							</span>
						</div>
						<i className="trip-line" />
						<span className="trip-seal">
							<AppIcon />
						</span>
					</div>
					<div className="trip-road" aria-hidden="true">
						<i />
					</div>
					<div className="trip-place trip-server" aria-hidden="true">
						<span className="diagram-name">
							{t("Your server", "Dein Server")}
						</span>
						<code
							id="trip-there"
							data-sequence={TRIP.map(
								({ password, cipher }) => `${password} ${cipher}`,
							).join("|")}
						>
							<Cipher text={TRIP[0].cipher} />
						</code>
					</div>
					<div className="trip-road" aria-hidden="true">
						<i />
					</div>
					<div className="trip-place" aria-hidden="true">
						<span className="diagram-name">
							{t("Your phone", "Dein Telefon")}
						</span>
						<span className="trip-seal">
							<AppIcon />
						</span>
						<i className="trip-line" />
						<div className="trip-field app">
							<small>{t("Password", "Passwort")}</small>
							<span className="secret" id="trip-arrived">
								<Password text={TRIP[0].password} />
							</span>
						</div>
					</div>
				</div>
				<ul className="columns wrap">
					<li>
						<b>{t("You type a password.", "Du tippst es ein.")}</b>{" "}
						{t(
							"Bittery encrypts it before it leaves your computer.",
							"Bittery verschlüsselt es, bevor es den Rechner verlässt.",
						)}
					</li>
					<li>
						<b>{t("Your server stores it.", "Dein Server hebt es auf.")}</b>{" "}
						{t(
							"It passes the encrypted password on to your other devices without decrypting it.",
							"Er bekommt es nur verschlüsselt und gibt es so an deine anderen Geräte weiter.",
						)}
					</li>
					<li>
						<b>{t("Your phone decrypts it.", "Dein Telefon öffnet es.")}</b>{" "}
						{t(
							"It uses your master password and Secret Key to unlock the keys it needs.",
							"Den Schlüssel dafür bildet es selbst, aus deinem Master-Passwort und deinem Secret Key.",
						)}
					</li>
				</ul>
			</section>
			<section className="section" id="server">
				<h2 className="wrap">
					{t("What’s on your server.", "Was auf deinem Server liegt.")}{" "}
					<span>
						{t(
							"Two views of the same item.",
							"Derselbe Eintrag, zweimal angesehen.",
						)}
					</span>
				</h2>
				<div
					className="twin wrap"
					role="img"
					aria-label={t(
						"On the left, the GitHub item in the app shows the username and password. On the right, the database shows the item type, version, and time of the last change. The contents are encrypted.",
						"Links der Eintrag GitHub in der App, mit lesbarem Benutzernamen und Passwort. Rechts derselbe Eintrag in der Datenbank: Lesbar sind nur die Art, die Version und die Zeit der letzten Änderung, der Inhalt ist verschlüsselt.",
					)}
				>
					<div className="twin-side" aria-hidden="true">
						<span className="twin-name">
							{t("In your app", "In deiner App")}
						</span>
						<div className="excerpt" inert>
							<div className="app" {...excerpt("item", lang)} />
						</div>
					</div>
					<div className="twin-side" aria-hidden="true">
						<span className="twin-name">
							{t("In the database", "In der Datenbank")}
						</span>
						<dl>
							<div>
								<dt>category</dt>
								<dd>login</dd>
							</div>
							<div>
								<dt>version</dt>
								<dd>4</dd>
							</div>
							<div className="full">
								<dt>updated_at</dt>
								<dd>2026-10-13 09:41:07+02</dd>
							</div>
							<div className="full">
								<dt>encrypted_data</dt>
								<dd>
									<Cipher text={IN_DATABASE} />
								</dd>
							</div>
						</dl>
					</div>
				</div>
				<div className="lists wrap">
					<section>
						<h3>{t("What it can read", "Das kann er lesen")}</h3>
						<dl>
							<div>
								<dt>{t("Account", "Konto")}</dt>
								<dd>
									<Terms>
										{t(
											"Your name, email address, public key, and the first few characters of both your Secret Key and your Recovery Key",
											"Name, E-Mail-Adresse, öffentlicher Schlüssel und jeweils der Anfang von Secret Key und Recovery Key",
										)}
									</Terms>
								</dd>
							</div>
							<div>
								<dt>{t("Vaults", "Tresore")}</dt>
								<dd>
									{t(
										"Name, color, icon, and each person’s role",
										"Name, Farbe und Symbol, dazu wer welche Rolle hat",
									)}
								</dd>
							</div>
							<div>
								<dt>Team</dt>
								<dd>
									{t(
										"Name, members, and pending invitations",
										"Name, Mitglieder und offene Einladungen",
									)}
								</dd>
							</div>
							<div>
								<dt>{t("Items", "Einträge")}</dt>
								<dd>
									{t(
										"Vault, item type, who last changed the item and when, and which items are your favorites",
										"Tresor, Art des Eintrags, letzte Änderung mit Person und Zeitpunkt und deine Favoriten",
									)}
								</dd>
							</div>
							<div>
								<dt>{t("Files", "Dateien")}</dt>
								<dd>
									{t(
										"File size and who uploaded it",
										"Größe und wer die Datei hochgeladen hat",
									)}
								</dd>
							</div>
							<div>
								<dt>{t("Devices", "Geräte")}</dt>
								<dd>
									<Terms>
										{t(
											"Device name, browser, operating system, IP address, and last connection",
											"Name, Browser, System, IP-Adresse und wann sie zuletzt da waren",
										)}
									</Terms>
								</dd>
							</div>
							<div>
								<dt>Links</dt>
								<dd>
									<Terms>
										{t(
											"Who shared each link, the recipient’s email address, when the link expires, and how often it’s been opened",
											"wer sie geteilt hat, für welche E-Mail-Adresse, wie lange sie gelten und wie oft sie geöffnet wurden",
										)}
									</Terms>
								</dd>
							</div>
							<div>
								<dt>Logos</dt>
								<dd>
									<Terms>
										{t(
											"Which sites it fetched icons from. The list has no names, but the operator can see the IP address that requested an icon",
											"von welchen Websites er eins geholt hat, ohne Namen. Bei der Anfrage ist die IP-Adresse zu sehen",
										)}
									</Terms>
								</dd>
							</div>
							<div>
								<dt>{t("Activity log", "Protokoll")}</dt>
								<dd>
									<Terms>
										{t(
											"Who did what and when. Sign-ins and account recovery include the IP address and browser",
											"wer wann was getan hat, bei Anmeldung und Wiederherstellung auch IP-Adresse und Browser",
										)}
									</Terms>
								</dd>
							</div>
						</dl>
					</section>
					<section>
						<h3>
							{t("What it stores encrypted", "Das liegt nur verschlüsselt da")}
						</h3>
						<dl>
							<div>
								<dt>{t("Items", "Einträge")}</dt>
								<dd>
									{t(
										"Titles, usernames, passwords, websites, notes, cards, IDs, one-time codes, passkeys, custom fields, and tags",
										"Titel, Benutzername, Passwort und Website, dazu Notizen, Karten, Ausweise, Einmalcodes, Passkeys, eigene Felder und Tags",
									)}
								</dd>
							</div>
							<div>
								<dt>{t("Files", "Dateien")}</dt>
								<dd>
									{t("Contents, file name, and type", "Inhalt, Name und Art")}
								</dd>
							</div>
							<div>
								<dt>{t("Keys", "Schlüssel")}</dt>
								<dd>
									{t(
										"Your vault keys and your private key",
										"die Schlüssel deiner Tresore und dein privater Schlüssel",
									)}
								</dd>
							</div>
							<div>
								<dt>Links</dt>
								<dd>
									{t(
										"The copy of the item you share",
										"die Kopie des Eintrags, die du teilst",
									)}
								</dd>
							</div>
						</dl>
					</section>
					<section>
						<h3>{t("What it never gets", "Das bekommt er nicht")}</h3>
						<dl>
							<div>
								<dt>{t("Password", "Passwort")}</dt>
								<dd>
									{t(
										"Your master password, even when you sign in",
										"dein Master-Passwort, auch nicht beim Anmelden",
									)}
								</dd>
							</div>
							<div>
								<dt>Secret Key</dt>
								<dd>
									{t(
										"The full key. It only knows the first part",
										"den ganzen, er kennt nur den Anfang",
									)}
								</dd>
							</div>
							<div>
								<dt>Recovery Key</dt>
								<dd>
									{t(
										"The full key. Only the first part is visible",
										"auch davon nur den Anfang",
									)}
								</dd>
							</div>
							<div>
								<dt>Links</dt>
								<dd>
									{t(
										"The key to open the link. It follows the #, and your browser leaves that part out when it contacts the server",
										"den Schlüssel dazu. Er steht hinter dem #, und diesen Teil schickt kein Browser mit",
									)}
								</dd>
							</div>
							<div>
								<dt>{t("Data breaches", "Datenlecks")}</dt>
								<dd>
									{t(
										"The results of your password checks",
										"was die Prüfung deiner Passwörter ergeben hat",
									)}
								</dd>
							</div>
						</dl>
					</section>
				</div>
				<p className="takeaway wrap">
					{t(
						"Anyone who steals the database gets everything in the first two lists. They still lack the secrets needed to open your items.",
						"Wer die Datenbank stiehlt, hat alles aus den ersten beiden Listen. Was in der dritten steht, fehlt ihm, und ohne das öffnet er keinen Eintrag.",
					)}
				</p>
			</section>
			<section className="section" id="keys">
				<h2 className="wrap">
					{t("Two secrets.", "Zwei Schlüssel.")}{" "}
					<span>
						{t(
							"A stolen database contains neither in full.",
							"In einer gestohlenen Datenbank fehlen beide.",
						)}
					</span>
				</h2>
				<div className="frame bento double">
					<article className="card card-lock">
						<div className="card-text">
							<h3>{t("Master password.", "Master-Passwort.")}</h3>{" "}
							<p>
								{t(
									"Only you know it. When you sign in, your device proves you know it without sending it to the server.",
									"Das kennst nur du. Beim Anmelden beweist dein Gerät, dass du es weißt, ohne es zu verschicken.",
								)}
							</p>
						</div>
						<div
							className="picture"
							role="img"
							aria-label={t(
								"The locked desktop app greets Lena and shows a master password field and a Touch ID button.",
								"Die gesperrte App am Rechner: Hallo, Lena. Darunter das Feld für das Master-Passwort und der Knopf Touch ID.",
							)}
						>
							<div className="app-window" inert>
								<span className="window-lights">
									<i />
									<i />
									<i />
								</span>
								<div className="excerpt">
									<div className="app desk" {...excerpt("locked", lang)} />
								</div>
							</div>
						</div>
					</article>
					<article className="card card-secret-key">
						<div className="card-text">
							<h3>Secret Key.</h3>{" "}
							<p>
								{t(
									"Your device generates it at random. You’ll find it on your Emergency Kit. You need to enter it once on each new device.",
									"Den würfelt dein Gerät. Er steht auf deinem Notfall-Kit, und jedes neue Gerät fragt einmal danach.",
								)}
							</p>
						</div>
						<div
							className="picture"
							role="img"
							aria-label={t(
								"The Secret Key on an Emergency Kit.",
								"Ausschnitt aus dem Notfall-Kit mit dem Secret Key.",
							)}
						>
							<div className="app" inert {...excerpt("kit", lang)} />
						</div>
					</article>
				</div>
				<p className="takeaway wrap">
					{t(
						"Your devices store your Secret Key. If someone gets hold of a device, they only need your master password to open your vaults. Choose a long one.",
						"Auf deinen Geräten ist der Secret Key gespeichert. Wer eins davon in die Hände bekommt, braucht nur noch dein Master-Passwort. Nimm deshalb ein langes.",
					)}
				</p>
			</section>
			<section className="section" id="trust">
				<h2 className="wrap">
					{t("When you trust your server.", "Wo du deinem Server vertraust.")}{" "}
					<span>{t("What you can check.", "Und wie du sichergehst.")}</span>
				</h2>
				<div
					className="compare wrap"
					id="compare"
					role="img"
					aria-label={t(
						"Both devices show Mist, Compass, Brush, Shore, Lark, Chalk, Needle, and Jacket. On the left, you see them under Jonas Albers on your device. On the right, Jonas sees them in his settings.",
						"Zwei Geräte zeigen dieselben acht Wörter: Nebel, Kompass, Pinsel, Ufer, Lerche, Kreide, Nadel, Jacke. Links auf deinem Gerät bei der Person Jonas Albers, rechts bei Jonas in den Einstellungen.",
					)}
				>
					<div className="twin-side" aria-hidden="true">
						<span className="twin-name">{t("Your device", "Dein Gerät")}</span>
						<div className="excerpt" inert>
							<div className="app" {...excerpt("eight-words-yours", lang)} />
						</div>
					</div>
					<div className="twin-side" aria-hidden="true">
						<span className="twin-name">
							{t("Jonas’s device", "Das Gerät von Jonas")}
						</span>
						<div className="excerpt" inert>
							<div className="app" {...excerpt("eight-words-jonas", lang)} />
						</div>
					</div>
				</div>
				<ul className="columns wrap">
					<li>
						<b>{t("Sharing a vault.", "Beim Teilen.")}</b>{" "}
						{t(
							"The first time you share with someone, your server gives your app their public key. Someone in control of the server at that moment could substitute a key of their own and read that vault.",
							"Beim ersten Teilen mit einer Person nennt der Server deiner App deren öffentlichen Schlüssel. Wer den Server dann kontrolliert, könnte einen eigenen Schlüssel angeben und den geteilten Tresor lesen.",
						)}
					</li>
					<li>
						<b>{t("Eight words.", "Acht Wörter.")}</b>{" "}
						{t(
							"They represent the key. If the words match on both devices, you have the right key. Your device remembers the first key it sees for each person and won’t accept a different one.",
							"Sie stehen für den Schlüssel. Sind sie bei euch beiden gleich, ist es der richtige. Dein Gerät merkt sich den ersten Schlüssel einer Person und nimmt danach keinen anderen.",
						)}
					</li>
					<li>
						<b>{t("On the web.", "Im Browser.")}</b>{" "}
						{t(
							"Your browser loads the web app from your server. Anyone who takes over the server could change the app. The desktop app, browser extension, and mobile apps come from other sources.",
							"Die Web-App lädst du von deinem Server. Wer ihn übernimmt, könnte sie verändern. Die Desktop-App, die Erweiterung und die Apps am Telefon kommen nicht von ihm.",
						)}
					</li>
				</ul>
			</section>
			<section className="section" id="address">
				<h2 className="wrap">
					{t(
						"Who can reach the sign-in page?",
						"Fremde kommen nicht bis zur Anmeldung.",
					)}{" "}
					<span>
						{t(
							"Part of your server address is secret.",
							"Die Adresse deines Servers hat einen geheimen Teil.",
						)}
					</span>
				</h2>
				<div className="frame bento double doors">
					<article className="card card-closed">
						<div className="card-text">
							<h3>{t("With a short address.", "Ohne den geheimen Teil.")}</h3>{" "}
							<p>
								{t(
									"Anyone with just the short address sees this page. It looks the same on every Bittery server.",
									"Wer nur die kurze Adresse kennt, sieht diese Seite. Sie ist bei jedem Bittery gleich.",
								)}
							</p>
						</div>
						<div
							className="picture"
							role="img"
							aria-label={t(
								"A white page says “You need the whole address here.”",
								"Eine weiße Seite: Hier geht es nur mit der ganzen Adresse weiter.",
							)}
						>
							<div className="excerpt" inert>
								<div className="srv" {...excerpt("closed-door", lang)} />
							</div>
						</div>
					</article>
					<article className="card card-open">
						<div className="card-text">
							<h3>{t("With a shared link.", "Mit einem geteilten Link.")}</h3>{" "}
							<p>
								{t(
									"Anyone can reach this one page. You can turn it off if you prefer.",
									"Diese eine Seite bleibt für alle offen. Wenn du das nicht willst, schaltest du sie ab.",
								)}
							</p>
						</div>
						<div
							className="picture"
							role="img"
							aria-label={t(
								"A white page says “Lena Brandt is sending you login details.” A Show button appears below.",
								"Eine weiße Seite: Lena Brandt schickt dir Zugangsdaten, darunter der Knopf Ansehen.",
							)}
						>
							<div className="excerpt" inert>
								<div className="srv" {...excerpt("shared-link", lang)} />
							</div>
						</div>
					</article>
				</div>
				<p className="takeaway wrap">
					{t(
						"The full address gets you to the sign-in page. You still need to sign in to open your vaults.",
						"Das ist die erste Tür, nicht die einzige. Wer die ganze Adresse hat, kommt bis zur Anmeldung, aber nicht weiter.",
					)}{" "}
					<a href={guidePath(lang, "self-hosting/address")}>
						{t("Change the secret part", "So änderst du den geheimen Teil")}
					</a>
				</p>
			</section>
			<section className="section" id="limits">
				<h2 className="wrap">
					{t("Where protection ends.", "Wovor Bittery nicht schützt.")}{" "}
					<span>
						{t("Three cases to keep in mind.", "Damit du es vorher weißt.")}
					</span>
				</h2>
				<ul className="columns wrap">
					<li>
						<b>{t("A compromised device.", "Ein befallenes Gerät.")}</b>{" "}
						{t(
							"Malware on your computer or phone can read your data once you unlock Bittery.",
							"Schadsoftware auf deinem Rechner oder Telefon kann mitlesen, sobald Bittery entsperrt ist.",
						)}
					</li>
					<li>
						<b>
							{t(
								"A lost device that’s offline.",
								"Ein verlorenes Gerät ohne Internet.",
							)}
						</b>{" "}
						{t(
							"You can sign it out remotely. It keeps its encrypted copy until it reconnects and learns that you signed it out.",
							"Du kannst es abmelden. Es löscht die Daten erst, wenn es den Server wieder erreicht und von der Abmeldung erfährt. Bleibt es offline, behält es die verschlüsselte Kopie.",
						)}
					</li>
					<li>
						<b>
							{t(
								"Passwords someone already knows.",
								"Was jemand schon gesehen hat.",
							)}
						</b>{" "}
						{t(
							"When you remove someone’s access, the vault needs a new key. An Owner or Admin of the vault replaces it. You’ll need to change any passwords that person knew.",
							"Entziehst du jemandem den Zugriff, braucht der Tresor einen neuen Schlüssel. Den wechselt der Inhaber oder ein Admin des Tresors. Passwörter, die die Person kannte, änderst du selbst.",
						)}
					</li>
				</ul>
			</section>
			<section className="section two-column wrap" id="cryptography">
				<div>
					<h2>{t("How it works", "Für Fachleute")}</h2>
					<p>
						{t(
							"Bittery’s apps and server share the same encryption code, written in Rust. In the browser, it runs as WebAssembly.",
							"Die Verschlüsselung ist einmal in Rust geschrieben. Alle Apps und der Server benutzen denselben Code, im Browser als WebAssembly.",
						)}
					</p>
					<p className="more-link">
						<a href="https://github.com/bittery-org/bittery/blob/main/SECURITY.md">
							SECURITY.md
							<Icon name="arrow-up-right" />
						</a>
						<a href="https://github.com/bittery-org/bittery/tree/main/packages/crypto/core">
							{t("Source code", "Quelltext")}
							<Icon name="arrow-up-right" />
						</a>
						<a href={guidePath(lang, "security/encryption-overview")}>
							{t("Encryption guide", "Verfahren erklärt")}
							<Icon name="arrow-right" />
						</a>
					</p>
				</div>
				<dl className="specs">
					<div>
						<dt>{t("Items and files", "Einträge und Dateien")}</dt>
						<dd>
							<Terms>
								{t(
									"AES-256-GCM with a fresh random nonce. Each item or file is bound to its vault and its own ID.",
									"AES-256-GCM mit frischem Zufallswert. Einträge sind an Tresor und Eintrag gebunden, Dateien an Tresor und Datei.",
								)}
							</Terms>
						</dd>
					</div>
					<div>
						<dt>{t("Key derivation", "Schlüssel aus dem Passwort")}</dt>
						<dd>
							{t(
								"Argon2id with 48 MiB of memory and 6 iterations using the master password and Secret Key, followed by HKDF-SHA256",
								"Argon2id mit 48 MiB Speicher und 6 Durchläufen aus Master-Passwort und Secret Key, danach HKDF-SHA256",
							)}
						</dd>
					</div>
					<div>
						<dt>{t("Sign-in", "Anmeldung")}</dt>
						<dd>
							<Terms>{t("4096-bit SRP-6a", "SRP-6a mit 4096 Bit")}</Terms>
						</dd>
					</div>
					<div>
						<dt>{t("Sharing", "Teilen mit anderen")}</dt>
						<dd>
							<Terms>
								{t(
									"HPKE with X25519 and ML-KEM-768, separately for each person",
									"HPKE mit X25519 und ML-KEM-768, für jede Person einzeln",
								)}
							</Terms>
						</dd>
					</div>
					<div>
						<dt>Secret Key</dt>
						<dd>
							{t(
								"135 random bits. The server knows only the first part.",
								"135 Bit Zufall. Vom Schlüssel kennt der Server nur den Anfang.",
							)}
						</dd>
					</div>
					<div>
						<dt>{t("Eight words", "Acht Wörter")}</dt>
						<dd>
							<Terms>
								{t(
									"103 bits of the public key’s SHA-256 hash, using a list of 7,776 words",
									"103 Bit aus dem SHA-256 des öffentlichen Schlüssels, 7.776 Wörter zur Auswahl",
								)}
							</Terms>
						</dd>
					</div>
					<div>
						<dt>{t("Sessions", "Sitzungen")}</dt>
						<dd>
							<Terms>
								{t(
									"The server stores only a SHA-256 hash of each 256-bit token. Sessions expire after 24 hours on the web or 30 days in desktop and mobile apps. Halfway through that period, an active app renews the session and the server sets a new expiry. The extension uses Desktop’s session.",
									"Der Server speichert nur den SHA-256-Hash des 256-Bit-Tokens. Eine Sitzung gilt im Web 24 Stunden und in den Apps für Computer und Handy 30 Tage. Ist die App aktiv, erneuert sie die Sitzung nach der Hälfte dieser Zeit. Die Frist beginnt dann von vorn. Die Erweiterung nutzt die Sitzung der Desktop-App.",
								)}
							</Terms>
						</dd>
					</div>
					<div>
						<dt>{t("Data breaches", "Datenlecks")}</dt>
						<dd>
							<Terms>
								{t(
									"Off until you turn it on. Then Have I Been Pwned gets the first five characters of a password’s SHA-1 hash and sees your IP address and, on the web, your server’s address.",
									"Aus, bis du die Prüfung einschaltest. Dann bekommt Have I Been Pwned die ersten fünf Zeichen eines SHA-1 und sieht deine IP-Adresse, im Browser auch die Adresse deines Servers.",
								)}
							</Terms>
						</dd>
					</div>
				</dl>
			</section>
			<section className="section two-column wrap" id="report">
				<div>
					<h2>{t("Found a flaw?", "Lücke gefunden?")}</h2>
					<p>
						<Terms>
							{t(
								"Please email us privately so we can fix it before anyone exploits it. Keep the details out of public issues.",
								"Bitte melde sie per E-Mail und nicht als öffentliches Issue. So können wir sie schließen, bevor andere sie ausnutzen.",
							)}
						</Terms>
					</p>
					<p>
						<a className="button primary" href="mailto:developer@qrawall.com">
							developer@qrawall.com
						</a>
					</p>
				</div>
				<dl className="specs">
					<div>
						<dt>{t("What to include", "Was hilft")}</dt>
						<dd>
							{t(
								"Steps to reproduce the issue, affected versions, and potential impact",
								"die Schritte, mit denen man sie nachstellt, die betroffenen Versionen und was sie anrichten kann",
							)}
						</dd>
					</div>
					<div>
						<dt>{t("Within 48 hours", "In 48 Stunden")}</dt>
						<dd>{t("You’ll hear back from us", "bekommst du eine Antwort")}</dd>
					</div>
					<div>
						<dt>{t("Within 7 days", "In 7 Tagen")}</dt>
						<dd>
							{t(
								"We aim to fix critical vulnerabilities or limit their impact",
								"wollen wir eine kritische Lücke schließen oder entschärfen",
							)}
						</dd>
					</div>
					<div>
						<dt>{t("Afterward", "Danach")}</dt>
						<dd>
							{t(
								"We’ll credit you in the release notes if you’d like",
								"nennen wir dich in den Hinweisen zur neuen Version, wenn du das möchtest",
							)}
						</dd>
					</div>
				</dl>
			</section>
		</>
	);
}
