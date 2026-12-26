// Evaluated before Playwright: `./chromium.ts` imports this module first, and Playwright reads
// these variables once when it loads. PWDEBUG (or its npm config fallbacks) turns on the
// Inspector, which opens a window and forces every launch to be headed; the Selenium variables
// hand launches to a remote grid instead of the local headless Chromium.
const debugVariables = [
	"PWDEBUG",
	"npm_config_pwdebug",
	"npm_package_config_pwdebug",
] as const;
const headlessDebugValues = new Set(["", "0", "false", "console"]);
const remoteBrowserVariables = [
	"SELENIUM_REMOTE_URL",
	"SELENIUM_REMOTE_CAPABILITIES",
] as const;

export function assertHeadlessPlaywrightEnvironment() {
	for (const variable of debugVariables) {
		const value = process.env[variable];
		if (value !== undefined && !headlessDebugValues.has(value))
			throw new Error(
				`Chromium test launches always use new headless mode; unset ${variable}, which opens the Playwright Inspector.`,
			);
	}
	for (const variable of remoteBrowserVariables) {
		if (process.env[variable] !== undefined)
			throw new Error(
				`Chromium test launches always use the local new headless mode; unset ${variable}.`,
			);
	}
}

assertHeadlessPlaywrightEnvironment();
