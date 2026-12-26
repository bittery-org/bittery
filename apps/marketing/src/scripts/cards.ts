import { isPlaying } from "./films/director";
import { addScene, all, maybe, one, reducedMotion, retire, t } from "./site";

// The two small cards beside the search.

type Wait = (ms: number) => Promise<void>;
/** While the search plays next to them, they wait. */
const untilSearchRests = async (wait: Wait) => {
	while (isPlaying("search")) await wait(250);
};

// Passphrases, as in the app: rolled on the device ------------------------------

const WORDS = t(
	"Pine Lamp Sail Pitcher Cloud Harbor Coat Chalk Pear Compass Ladder Shell Mist Oven Brush Spring Shelf Saddle Inkwell Shore Bird Meadow Circus Anchor Breeze Thistle Feather Garden Elder Island Jacket Tile Lark Poppy Needle Organ Pepper Rocket Swing Drum",
	"Kiefer Lampe Segel Krug Wolke Hafen Mantel Kreide Birne Kompass Leiter Muschel Nebel Ofen Pinsel Quelle Regal Sattel Tinte Ufer Vogel Wiese Zirkus Anker Brise Distel Feder Garten Holunder Insel Jacke Kachel Lerche Mohn Nadel Orgel Pfeffer Rakete Schaukel Trommel",
).split(" ");
const LETTERS = "abdefghiklmnoprstuvwz";
const random = (n: number) => crypto.getRandomValues(new Uint32Array(1))[0] % n;
const count = one<HTMLInputElement>("#word-count");
const output = one("#password");

const newPassphrase = () => {
	const n = Number(count.value);
	const left = [...WORDS];
	const words = Array.from(
		{ length: n },
		() => left.splice(random(left.length), 1)[0],
	);
	output.innerHTML = [
		...words.map((word) => `<span>${word}<u>-</u></span>`),
		`<span><i>${10 + random(90)}</i></span>`,
	].join("<wbr>");
	one("#word-count-value").textContent = String(n);
	count.style.setProperty("--p", `${((n - 3) / 5) * 100}%`);
};

/** Something of the same kind, for the reels to pass by. */
const similar = (letter: string, isFirst: boolean) => {
	if (/\d/.test(letter)) return random(10);
	if (letter === "-") return "-";
	const other = LETTERS[random(LETTERS.length)];
	return isFirst ? other.toUpperCase() : other;
};
/** The reels lie on top of the finished passphrase. Below them it stands as text all the time. */
const rollPassphrase = () => {
	newPassphrase();
	if (reducedMotion.matches) return;
	one("#renew svg").animate(
		[{ transform: "none" }, { transform: "rotate(360deg)" }],
		{ duration: 900, easing: "cubic-bezier(0.3, 0, 0.1, 1)" },
	);
	maybe(".reels")?.remove();
	const reels = output.cloneNode(true) as HTMLElement;
	reels.removeAttribute("id");
	reels.removeAttribute("aria-live");
	reels.setAttribute("aria-hidden", "true");
	reels.className = "secret reels";
	output.after(reels);
	output.style.opacity = "0";
	reels.style.left = `${output.offsetLeft}px`;
	reels.style.top = `${output.offsetTop}px`;
	reels.style.width = `${output.offsetWidth}px`;

	let last: Animation | undefined;
	all("span", reels).forEach((word, i) => {
		// The hyphen and the number have a color of their own.
		const letters = [...word.childNodes].flatMap((node) =>
			[...(node.textContent ?? "")].map((letter) => ({
				letter,
				isHyphen: node.nodeName === "U",
			})),
		);
		word.textContent = "";
		letters.forEach(({ letter, isHyphen }, j) => {
			const turns = 5 + i * 2 + (j % 3);
			const reel = document.createElement("span");
			reel.className = "reel";
			const strip = document.createElement(isHyphen ? "u" : "span");
			strip.style.display = "block";
			if (/\d/.test(letter)) strip.style.color = "var(--c-num, inherit)";
			const passing = Array.from({ length: turns }, () =>
				similar(letter, j === 0),
			);
			strip.innerHTML = [...passing, letter].map((x) => `<i>${x}</i>`).join("");
			reel.append(strip);
			word.append(reel);
			last = strip.animate(
				[{ transform: "none" }, { transform: `translateY(${-turns}lh)` }],
				{
					duration: 420 + i * 190 + j * 22,
					easing: "cubic-bezier(0.2, 0.55, 0.2, 1)",
					fill: "both",
				},
			);
		});
		word.animate([{ scale: 1 }, { scale: 1.07 }, { scale: 1 }], {
			duration: 320,
			delay: 420 + i * 190 + letters.length * 22 - 90,
			easing: "cubic-bezier(0.3, 0, 0.3, 1)",
		});
	});
	last?.finished.then(
		() => {
			if (!reels.isConnected) return;
			reels.remove();
			output.style.opacity = "";
		},
		() => {},
	);
};

const passphrases = addScene(
	one(".card-words"),
	async (wait) => {
		await untilSearchRests(wait);
		rollPassphrase();
		await wait(1600);
	},
	() => {},
	7000,
);
one("#renew").addEventListener("click", () => {
	retire(passphrases);
	rollPassphrase();
});
count.addEventListener("input", () => {
	retire(passphrases);
	newPassphrase();
});

// One-time code: the seconds run down quickly, then the new code rolls in digit by digit ------------------------------

const CODES = ["218513", "704962", "391048", "856270"];
const CIRCLE = 50.27;
const card = one("#code");
const code = one(".code", card);
const timer = one(".left", card);
const seconds = timer.lastElementChild?.lastElementChild as HTMLElement;
const circle = one<SVGElement>(".ring .p", card);
let current = 0;

code.innerHTML = [CODES[0].slice(0, 3), CODES[0].slice(3)]
	.map((half) => `<span>${[...half].map((d) => `<b>${d}</b>`).join("")}</span>`)
	.join("");
const showSeconds = (left: number) => {
	seconds.textContent = String(left);
	circle.style.strokeDashoffset = String(CIRCLE * (1 - left / 30));
	timer.classList.toggle("late", left < 6);
};
addScene(
	card.closest(".card") as HTMLElement,
	async (wait) => {
		await untilSearchRests(wait);
		for (let left = 27; left > 2; left--) {
			showSeconds(left);
			await wait(28);
		}
		for (const left of [2, 1]) {
			await wait(900);
			showSeconds(left);
		}
		await wait(900);
		current = (current + 1) % CODES.length;
		showSeconds(30);
		all("b", code).forEach((digit, i) => {
			digit.innerHTML = `<i>${digit.textContent}</i><i>${CODES[current][i]}</i>`;
			const [before, after] = all("i", digit);
			const timing: KeyframeAnimationOptions = {
				duration: 620,
				delay: i * 70,
				easing: "cubic-bezier(0.4, 0, 0.2, 1)",
				fill: "both",
			};
			before.animate(
				[
					{ transform: "none" },
					{ transform: "rotateX(92deg)", offset: 0.7 },
					{ transform: "rotateX(92deg)" },
				],
				timing,
			);
			after.animate(
				[
					{ transform: "rotateX(-92deg)" },
					{ transform: "rotateX(8deg)", offset: 0.7 },
					{ transform: "none" },
				],
				timing,
			);
		});
		for (const left of [29, 28]) {
			await wait(1000);
			showSeconds(left);
		}
	},
	() => {
		all("b", code).forEach((digit, i) => {
			digit.textContent = CODES[current][i];
		});
		showSeconds(28);
	},
	9000,
);
showSeconds(28);
