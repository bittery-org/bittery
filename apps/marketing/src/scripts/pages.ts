// Security and Apps.
import { addScene, all, maybe, one, t } from "./site";

// Security: a new password travels encrypted across the server to the other device.
const trip = maybe("#trip");
if (trip) {
	const here = one("#trip-here");
	const there = one("#trip-there");
	const arrived = one("#trip-arrived");
	const [outbound, onward] = all(".trip-road i", trip);
	const sequence = (there.dataset.sequence ?? "")
		.split("|")
		.map((x) => x.split(" "));
	let current = 0;

	const paintPassword = (text: string) =>
		[...text]
			.map((c) => {
				if (/\d/.test(c)) return `<i>${c}</i>`;
				return /[a-z]/i.test(c) ? `<s>${c}</s>` : `<u>${c}</u>`;
			})
			.join("");
	const paintCipher = (text: string) => text.replace(/\d+/g, "<i>$&</i>");
	type Wait = (ms: number) => Promise<void>;
	const type = async (
		field: HTMLElement,
		paint: (text: string) => string,
		before: string,
		after: string,
		ms: number,
		wait: Wait,
	) => {
		for (let i = 1; i <= after.length; i++) {
			field.innerHTML = paint(after.slice(0, i) + before.slice(i));
			await wait(ms);
		}
	};
	const travel = (dot: HTMLElement, wait: Wait) => {
		const road = dot.parentElement as HTMLElement;
		const across = road.clientWidth > road.clientHeight;
		const move = across
			? `translateX(${road.clientWidth}px)`
			: `translateY(${road.clientHeight}px)`;
		dot.animate(
			[
				{ opacity: 0, transform: "none" },
				{ opacity: 1, offset: 0.15 },
				{ opacity: 1, offset: 0.85 },
				{ opacity: 0, transform: move },
			],
			{ duration: 400, easing: "linear" },
		);
		return wait(400);
	};

	addScene(
		trip,
		async (wait) => {
			const next = (current + 1) % sequence.length;
			const [password0, cipher0] = sequence[current];
			const [password1, cipher1] = sequence[next];
			await type(here, paintPassword, password0, password1, 60, wait);
			await wait(500);
			await travel(outbound, wait);
			await type(there, paintCipher, cipher0, cipher1, 8, wait);
			await wait(500);
			await travel(onward, wait);
			await type(arrived, paintPassword, password0, password1, 24, wait);
			current = next;
			await wait(400);
		},
		() => {
			const [password, cipher] = sequence[current];
			here.innerHTML = arrived.innerHTML = paintPassword(password);
			there.innerHTML = paintCipher(cipher);
		},
		6000,
	);
}

// Apps: what fits this device stands in front. The others stay where they are.
const systemOfThisDevice = () => {
	const agent = navigator.userAgent;
	const isIpad = /Macintosh/.test(agent) && navigator.maxTouchPoints > 1;
	if (/iPhone|iPod|iPad/.test(agent) || isIpad) return "iphone";
	if (/Android/.test(agent)) return "android";
	if (/Mac/.test(agent)) return "mac";
	if (/Win/.test(agent)) return "windows";
	if (/Linux|X11/.test(agent) && !/CrOS/.test(agent)) return "linux";
	return "";
};
const matchButton = maybe<HTMLAnchorElement>("#match-button");
if (matchButton) {
	const system = systemOfThisDevice();
	const target = system && maybe<HTMLAnchorElement>(`#${system} a.button`);
	const texts: Record<string, string[]> = {
		mac: [
			t("For your Mac", "Für deinen Mac"),
			t("Download for macOS", "Für macOS laden"),
			t("For Macs with Apple silicon.", "Für Macs mit Apple-Chip."),
		],
		windows: [
			t("For your PC", "Für deinen PC"),
			t("Download for Windows", "Für Windows laden"),
			t("Includes an installer.", "Mit Installer."),
		],
		linux: [
			t("For your computer", "Für deinen Rechner"),
			t("Download for Linux", "Für Linux laden"),
			t("AppImage", "Als AppImage."),
		],
		iphone: [
			t("For your iPhone", "Für dein iPhone"),
			t("Download on the App Store", "Im App Store laden"),
			"",
		],
		android: [
			t("For your phone", "Für dein Telefon"),
			t("Get it on Google Play", "Bei Google Play laden"),
			"",
		],
	};
	if (target) {
		const [label, action, note] = texts[system];
		one("#match-label").textContent = label;
		one("span", matchButton).textContent = action;
		one("#match-note").textContent = note;
		one("#match-note").hidden = !note;
		matchButton.href = target.href;
		const row = maybe(`.downloads #${system}`);
		if (row) {
			row.classList.add("yours");
			one("b", row).dataset.yours = t("your system", "dein System");
		}
	}
}
