import "./cards";
import "./faq";
import { roles as cards } from "./films/cards";
import { roles as devices } from "./films/devices";
import { direct } from "./films/director";
import { roles as encryption } from "./films/encryption";
import { headline } from "./films/headline";
import { roles as opening } from "./films/opening";
import { roles as recovery } from "./films/recovery";
import { roles as search } from "./films/search";
import { roles as setup } from "./films/setup";
import { roles as signIn } from "./films/sign-in";
import { roles as statement } from "./films/statement";
import { roles as wheel } from "./films/wheel";
import { all, reducedMotion } from "./site";
import "./header";

const headlines = all(".section > h2, .faq > h2").map((el, index) => ({
	name: `headline ${index}`,
	el,
	build: headline,
	threshold: 0.35,
	index,
}));

// The films measure text, so they need the fonts first.
document.fonts.ready.then(() => {
	if (reducedMotion.matches) {
		document.documentElement.classList.remove("animated");
		return;
	}
	direct([
		...opening,
		...signIn,
		...search,
		...cards,
		...devices,
		...encryption,
		...recovery,
		...statement,
		...wheel,
		...setup,
		...headlines,
	]);
});
