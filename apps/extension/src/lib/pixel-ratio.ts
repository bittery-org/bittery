/** Says when a pixel of here gets another size on the screen, as with the zoom of the browser. */
export function onPixelRatio(hear: () => void, signal: AbortSignal): void {
	matchMedia(`(resolution: ${devicePixelRatio}dppx)`).addEventListener(
		"change",
		() => {
			hear();
			onPixelRatio(hear, signal);
		},
		{ once: true, signal },
	);
}
