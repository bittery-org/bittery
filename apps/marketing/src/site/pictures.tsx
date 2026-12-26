import { Icon, Mark } from "./icons";
import { type Lang, translator } from "./language";

// The small parts that the pictures are made of.

/** The services of the example: how their tile looks, and how large the logo is in it, in percent. */
const LOGOS = {
	google: { kind: "mark", hue: 85, tint: 0, width: 60, left: 20.6, top: 20 },
	github: { kind: "dark", hue: 243, tint: 0.02, width: 60, left: 20, top: 20 },
	figma: { kind: "mark", hue: 288, tint: 0, width: 66, left: 17, top: 17 },
	wolkenkiste: {
		kind: "own",
		hue: 246,
		tint: 0.02,
		width: 102,
		left: -1,
		top: -1,
	},
	netflix: { kind: "own", hue: 27, tint: 0.02, width: 102, left: -1, top: -1 },
	stripe: { kind: "own", hue: 273, tint: 0.02, width: 102, left: -1, top: -1 },
	paypal: {
		kind: "mark",
		hue: 240,
		tint: 0.02,
		width: 60,
		left: 20,
		top: 20,
		lift: 1.92,
	},
	hetzner: {
		kind: "mark",
		hue: 20,
		tint: 0.02,
		width: 72,
		left: 14,
		top: 14,
		lift: 1.82,
	},
};
type LogoName = keyof typeof LOGOS;
export const Logo = ({ name }: { name: LogoName }) => {
	const { kind, hue, tint, width, left, top, ...rest } = LOGOS[name];
	return (
		<span className={`logo ${kind}`} style={{ "--h": hue, "--t": tint }}>
			<img
				alt=""
				src={`/logos/${name}.svg`}
				style={{
					width: `${width}%`,
					left: `${left}%`,
					top: `${top}%`,
					...("lift" in rest && { "--lift": rest.lift }),
				}}
			/>
		</span>
	);
};

const Arrow = ({ className }: { className?: string }) => (
	<svg className={className} viewBox="0 0 24 24" aria-hidden="true">
		<path d="M5 3.2v15.6c0 .7.8 1 1.3.6l3.9-3.8 2.5 5.7 2.9-1.3-2.5-5.6h5.3c.7 0 1-.8.5-1.3L6.3 2.7C5.8 2.2 5 2.5 5 3.2z" />
	</svg>
);
/** The pointer of a film, and the finger that takes its place on a phone. */
export const Pointer = () => (
	<>
		<Arrow className="pointer" />
		<i className="finger" />
	</>
);
export const Thief = ({ lang }: { lang: Lang }) => (
	<div className="thief">
		<Arrow />
		<b>{translator(lang)("Unknown", "Unbekannt")}</b>
	</div>
);

/** The sign of Bittery in a field, and the check mark once it has filled it in. */
export const FieldMark = () => (
	<span className="i-lay">
		<span className="sg">
			<Mark />
			<Icon name="check" />
		</span>
	</span>
);

// Passwords and ciphertext. Digits and signs have a color of their own, as in the app.

const split = (text: string, pattern: RegExp) =>
	[...text.matchAll(pattern)].map(([piece], i) => ({ piece, key: i }));

export const Password = ({ text }: { text: string }) =>
	split(text, /./g).map(({ piece, key }) => {
		if (/\d/.test(piece)) return <i key={key}>{piece}</i>;
		return /[a-z]/i.test(piece) ? (
			<s key={key}>{piece}</s>
		) : (
			<u key={key}>{piece}</u>
		);
	});
export const Cipher = ({ text, length }: { text: string; length?: number }) =>
	split(text.slice(0, length), /\d+|\D+/g).map(({ piece, key }) =>
		/\d/.test(piece) ? <i key={key}>{piece}</i> : piece,
	);

/** What somebody sees who opens an item in the stolen database: one text for each of the three rows. */
export const Wall = ({ rows }: { rows: string[] }) =>
	rows.map((text) => (
		<div className="wall-text" key={text}>
			{Array.from({ length: 9 }, (_, i) => {
				// The line in the middle is the one that stood in the row.
				const start = i === 4 ? 0 : 60 + i * 44;
				return (
					<span key={start}>
						<Cipher text={text.slice(start, start + 44)} />
					</span>
				);
			})}
		</div>
	));

export const Passphrase = ({ lang }: { lang: Lang }) => {
	const t = translator(lang);
	const words = t(
		"Pine Lamp Sail Shell Garden",
		"Kiefer Lampe Segel Muschel Garten",
	);
	return (
		<>
			{words.split(" ").map((word) => (
				<span key={word} className="nowrap">
					{word}
					<u>-</u>
					<wbr />
				</span>
			))}
			<i>46</i>
		</>
	);
};

// The wheel for families and teams: eight items and who can see them. The film turns it, see scripts/films/wheel.ts.
// Without scripts it stands as it is calculated here.

const VAULTS = {
	private: { color: "petrol", icon: "user-round", en: "Private", de: "Privat" },
	family: { color: "orange", icon: "heart", en: "Family", de: "Familie" },
	team: { color: "blue", icon: "users", en: "Team", de: "Team" },
	accounting: {
		color: "gold",
		icon: "piggy-bank",
		en: "Accounting",
		de: "Buchhaltung",
	},
	server: { color: "green", icon: "terminal", en: "Server", de: "Server" },
};
/** Whoever is in the picture: the reader is Lena Brandt. */
const PEOPLE = ["LB", "JA", "MH"];
const ITEMS: {
	name: LogoName | "wifi";
	vault?: keyof typeof VAULTS;
	people: number;
}[] = [
	{ name: "netflix", vault: "family", people: 3 },
	{ name: "paypal", vault: "private", people: 1 },
	{ name: "figma", vault: "team", people: 3 },
	{ name: "hetzner", vault: "server", people: 2 },
	{ name: "github", vault: "private", people: 1 },
	{ name: "wifi", vault: "family", people: 3 },
	{ name: "wolkenkiste", people: 0 },
	{ name: "stripe", vault: "accounting", people: 3 },
];
const NAMES: Partial<Record<LogoName, string>> = {
	netflix: "Netflix",
	paypal: "PayPal",
	figma: "Figma",
	hetzner: "Hetzner",
	github: "GitHub",
	wolkenkiste: "Wolkenkiste",
	stripe: "Stripe",
};
const placeOnWheel = (index: number) => {
	const rows = index <= 4 ? index : index - ITEMS.length;
	const degrees = rows * 23;
	const angle = (degrees * Math.PI) / 180;
	const y = (Math.sin(angle) * 350).toFixed(1);
	const z = ((Math.cos(angle) - 1) * 350).toFixed(1);
	const fade = 0.4 * (1 - (Math.abs(rows) - 1) / 2.2);
	return {
		visibility: Math.abs(degrees) < 84 ? "visible" : "hidden",
		transform: `perspective(1500px) translate3d(0,${y}px,${z}px) rotateX(${-degrees}deg)`,
		opacity: rows === 0 ? 1 : Math.max(0, fade),
	} as const;
};
export const Wheel = ({ lang }: { lang: Lang }) => {
	const t = translator(lang);
	const viewers = [
		t("Opens only once", "Geht nur einmal auf"),
		t("Only you", "Nur du"),
		t("You and Jonas", "Du und Jonas"),
		t("You, Jonas and Mila", "Du, Jonas und Mila"),
	];
	return ITEMS.map(({ name, vault: vaultName, people }, index) => {
		const vault = vaultName && VAULTS[vaultName];
		return (
			<div className="wheel-row app" style={placeOnWheel(index)} key={name}>
				{name === "wifi" ? (
					<span className="logo sign">
						<Icon name="wifi" />
					</span>
				) : (
					<Logo name={name} />
				)}
				<div className="what">
					<b>{name === "wifi" ? t("Wi-Fi", "WLAN") : NAMES[name]}</b>
					<span>
						{vault && (
							<span className="vm" style={{ "--v": `var(--v-${vault.color})` }}>
								<Icon name={vault.icon} />
							</span>
						)}
						<em className="on-desktop">
							{vault
								? t(vault.en, vault.de)
								: t("Shared by link", "Per Link geteilt")}
						</em>
						<em className="on-phone">{viewers[people]}</em>
					</span>
				</div>
				<div className="avatars" style={{ "--k": Math.max(0, people - 1) }}>
					<span className="viewers">{viewers[people]}</span>
					{PEOPLE.slice(0, people).map((initials, i) => (
						<i
							className={i === 0 ? "avatar is-you" : "avatar"}
							style={{ "--j": people - 1 - i }}
							key={initials}
						>
							{initials}
						</i>
					))}
					{people === 0 && (
						<i className="avatar guest">
							<Icon name="share-2" />
						</i>
					)}
				</div>
			</div>
		);
	});
};
