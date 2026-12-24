import { isEmail } from "../../outside/email";

/** What many people have an account at. The name leads to the address, and the address to the name. */
const SERVICES =
	`adobe.com:Adobe airbnb.com:Airbnb amazon.com:Amazon apple.com:Apple atlassian.com:Atlassian
audible.com:Audible booking.com:Booking.com bvg.de:BVG canva.com:Canva cloudflare.com:Cloudflare
commerzbank.de:Commerzbank dazn.com:DAZN deezer.com:Deezer dhl.de:DHL discord.com:Discord
disneyplus.com:Disney+ docker.com:Docker dropbox.com:Dropbox duolingo.com:Duolingo ebay.com:eBay
etsy.com:Etsy facebook.com:Facebook figma.com:Figma github.com:GitHub gitlab.com:GitLab google.com:Google
hetzner.com:Hetzner ikea.com:IKEA instagram.com:Instagram ionos.com:IONOS klarna.com:Klarna
kleinanzeigen.de:Kleinanzeigen komoot.com:komoot lidl.de:Lidl linkedin.com:LinkedIn
lufthansa.com:Lufthansa mailbox.org:mailbox.org mailchimp.com:Mailchimp microsoft.com:Microsoft
mozilla.org:Mozilla n26.com:N26 netflix.com:Netflix nintendo.com:Nintendo notion.so:Notion o2.de:o2
openai.com:OpenAI openstreetmap.org:OpenStreetMap otto.de:OTTO paypal.com:PayPal pinterest.com:Pinterest
playstation.com:PlayStation proton.me:Proton reddit.com:Reddit rewe.de:REWE ryanair.com:Ryanair
samsung.com:Samsung shopify.com:Shopify signal.org:Signal slack.com:Slack sonos.com:Sonos
soundcloud.com:SoundCloud spotify.com:Spotify steampowered.com:Steam stripe.com:Stripe
sumup.com:SumUp telegram.org:Telegram tiktok.com:TikTok trello.com:Trello twitch.tv:Twitch uber.com:Uber
udemy.com:Udemy vinted.com:Vinted vodafone.de:Vodafone wetransfer.com:WeTransfer whatsapp.com:WhatsApp
wikipedia.org:Wikipedia wise.com:Wise xing.com:XING youtube.com:YouTube zalando.com:Zalando zoom.us:Zoom`
		.split(/\s+/)
		.map((entry) => entry.split(":"))
		.map(([website = "", name = ""]) => ({ website, name }));

interface Service {
	name: string;
	website: string;
}

/** "https://www.Netflix.com/browse" is netflix.com. */
export const hostOf = (address: string): string =>
	address
		.trim()
		.toLowerCase()
		.replace(/^https?:\/\//, "")
		.replace(/^www\./, "")
		.split(/[/?#]/)[0] ?? "";

/** Whether somebody has written an address to its end, so that asking for its picture makes sense. */
export const isWebsite = (text: string): boolean =>
	/^[^\s.:]+(\.[^\s.:]+)*\.[a-z]{2,}$/.test(hostOf(text));

const wordsOf = (text: string) =>
	text
		.toLowerCase()
		.split(/[^\p{L}\d+]+/u)
		.filter(Boolean);

/** Guesses a website from a name and a name from a website, for a new Item. */
export class Naming {
	private readonly services: { words: string[]; service: Service }[];

	/** What the Account has already comes first: its addresses are the ones that this person uses. */
	constructor(known: readonly { title: string; url?: string }[] = []) {
		const seen = new Map<string, Service>();
		for (const { title, url } of known)
			if (url && isWebsite(url) && !isWebsite(title))
				seen.set(title.toLowerCase(), { name: title, website: hostOf(url) });
		for (const service of SERVICES)
			if (!seen.has(service.name.toLowerCase()))
				seen.set(service.name.toLowerCase(), service);
		this.services = [...seen.values()]
			.map((service) => ({ words: wordsOf(service.name), service }))
			.filter(({ words }) => words.length > 0)
			.sort((a, b) => b.words.length - a.words.length);
	}

	/** Only whole words count, and "Google Ads" wins over "Google". */
	private serviceIn(text: string): Service | undefined {
		const words = wordsOf(text);
		return this.services.find(({ words: wanted }) =>
			words.some((_, at) =>
				wanted.every((word, index) => words[at + index] === word),
			),
		)?.service;
	}

	websiteFor(name: string): string {
		return isWebsite(name)
			? hostOf(name)
			: (this.serviceIn(name)?.website ?? "");
	}

	nameFor(website: string): string {
		if (!isWebsite(website)) return "";
		const host = hostOf(website);
		const known =
			this.services.find(({ service }) => service.website === host)?.service ??
			this.serviceIn(host.split(".").at(-2) ?? "");
		if (known) return known.name;
		const word = host.split(".").at(-2) ?? host;
		return word.charAt(0).toUpperCase() + word.slice(1);
	}
}

/** The addresses that somebody signs in with most. The ones used in this Vault count more. */
export function frequentAddresses(
	items: readonly { category: string; username?: string; vaultId: string }[],
	vaultId: string,
): string[] {
	const uses = new Map<string, number>();
	for (const item of items) {
		if (item.category !== "login" || !isEmail(item.username ?? "")) continue;
		const address = item.username ?? "";
		const weight = item.vaultId === vaultId ? 3 : 1;
		uses.set(address, (uses.get(address) ?? 0) + weight);
	}
	return [...uses]
		.sort(([, a], [, b]) => b - a)
		.slice(0, 2)
		.map(([address]) => address);
}
