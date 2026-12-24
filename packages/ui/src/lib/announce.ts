/** Long enough to be read, and gone before somebody comes across it on another page. */
const STAYS_FOR = 5_000;

let region: HTMLElement | undefined;
let clearing: ReturnType<typeof setTimeout> | undefined;

/** Tells a screen reader what others see: "Password copied", "12 Items found". */
export function announce(text: string) {
	if (!region?.isConnected) {
		region = document.createElement("div");
		region.setAttribute("aria-live", "polite");
		region.className = "sr-only";
		document.body.append(region);
	}
	region.textContent = "";
	const target = region;
	// The same text twice is only read twice if the region was empty in between.
	setTimeout(() => {
		target.textContent = text;
	}, 40);
	clearTimeout(clearing);
	clearing = setTimeout(() => {
		target.textContent = "";
	}, STAYS_FOR);
}
