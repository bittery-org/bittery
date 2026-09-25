// Must stay the first import: this side-effect import rejects a headed or remote Playwright
// environment before Playwright loads and caches it.
import "./chromium-environment.ts";
import { chromium } from "playwright";
import { assertHeadlessPlaywrightEnvironment } from "./chromium-environment.ts";

// Every client Runtime Chromium suite launches through this module. It always runs Chromium's
// new headless mode: the full Chromium build (`channel: "chromium"`) with `--headless`, which
// keeps headed-Chrome behavior, including MV3 extensions, without opening a window or needing
// a display server. Callers cannot select a headed browser, another binary or a devtools window.
type LaunchOptions = NonNullable<Parameters<typeof chromium.launch>[0]>;
type PersistentContextOptions = NonNullable<
	Parameters<typeof chromium.launchPersistentContext>[1]
>;
type ForcedOption = "headless" | "channel" | "executablePath" | "devtools";

export type HeadlessLaunchOptions = Omit<LaunchOptions, ForcedOption>;
export type HeadlessPersistentContextOptions = Omit<
	PersistentContextOptions,
	ForcedOption
>;
export type HeadlessBrowser = Awaited<ReturnType<typeof chromium.launch>>;
export type HeadlessPersistentContext = Awaited<
	ReturnType<typeof chromium.launchPersistentContext>
>;

const forcedOptions: readonly ForcedOption[] = [
	"headless",
	"channel",
	"executablePath",
	"devtools",
];

export function forcedHeadlessOptions<
	Options extends HeadlessLaunchOptions | HeadlessPersistentContextOptions,
>(options: Options = {} as Options) {
	assertHeadlessPlaywrightEnvironment();
	for (const option of forcedOptions) {
		if (option in options)
			throw new Error(
				`Chromium test launches always use new headless mode; remove "${option}".`,
			);
	}
	// Without Playwright's default arguments Chromium would drop `--headless` and open a window.
	const { ignoreDefaultArgs } = options;
	// Playwright treats any defined non-array value as "ignore every default argument".
	if (
		(ignoreDefaultArgs !== undefined && !Array.isArray(ignoreDefaultArgs)) ||
		(Array.isArray(ignoreDefaultArgs) &&
			ignoreDefaultArgs.some((argument) =>
				/^--?(no-)?headless/i.test(argument),
			))
	)
		throw new Error(
			"Chromium test launches must keep Playwright's --headless argument.",
		);
	if (options.args?.some((argument) => /^--?(no-)?headless/i.test(argument)))
		throw new Error(
			"Chromium test launches must not override the --headless argument.",
		);
	return { ...options, headless: true, channel: "chromium" } as const;
}

export function launchHeadlessChromium(
	options?: HeadlessLaunchOptions,
): Promise<HeadlessBrowser> {
	return chromium.launch(forcedHeadlessOptions(options));
}

export function launchHeadlessPersistentChromium(
	userDataDirectory: string,
	options?: HeadlessPersistentContextOptions,
): Promise<HeadlessPersistentContext> {
	return chromium.launchPersistentContext(
		userDataDirectory,
		forcedHeadlessOptions(options),
	);
}
