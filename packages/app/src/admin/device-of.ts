import type { AuditEventNetwork } from "@bittery/client-runtime/protocol";
import { m } from "@bittery/i18n/paraglide/messages";

/** An iPhone also calls itself a Mac, and Android also Linux, so they come first. */
const SYSTEMS = [
	["iPhone", /iPhone/],
	["iPad", /iPad/],
	["Android", /Android/],
	["Windows", /Windows/],
	["macOS", /Mac OS X|Macintosh/],
	["Linux", /Linux/],
] as const;

/** "Chrome on macOS", from what a browser says about itself. */
export function deviceOf({
	maskedUserAgent: browser,
	fullUserAgent,
}: Pick<AuditEventNetwork, "maskedUserAgent" | "fullUserAgent">):
	| string
	| null {
	const [system] =
		SYSTEMS.find(([, sign]) => sign.test(fullUserAgent ?? "")) ?? [];
	return browser && system
		? m.device_software({ browser, system })
		: (browser ?? system ?? null);
}
