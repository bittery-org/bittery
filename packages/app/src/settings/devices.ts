import type { RuntimeDeviceSession } from "@bittery/client-runtime/client";
import { useRuntimeDeviceSessions } from "@bittery/client-runtime/react";
import { m } from "@bittery/i18n/paraglide/messages";
import { getLocale } from "@bittery/i18n/paraglide/runtime";
import { ago } from "./setting-dates";

export type Device = RuntimeDeviceSession;

/** The name somebody gave it. Until then the Server calls it "Firefox on Windows", in English only. */
export function nameOfDevice({
	deviceName,
	browserName: browser,
	osName: system,
}: Pick<Device, "deviceName" | "browserName" | "osName">): string {
	if (browser && system && deviceName === `${browser} on ${system}`)
		return m.device_software({ browser, system });
	const [, phone] =
		deviceName?.match(/^Bittery on ((?:Android|iOS|iPadOS).*)$/) ?? [];
	if (phone) return m.device_software({ browser: "Bittery", system: phone });
	return deviceName || m.device_unnamed();
}

/** "Firefox 134 on Windows". Browsers no longer tell which version of the system they run on. */
export function softwareOf(device: Device): string {
	const { browserName, browserVersion, osName: system } = device;
	const browser =
		browserName &&
		[browserName, browserVersion?.split(".")[0]].filter(Boolean).join(" ");
	if (browser && system) return m.device_software({ browser, system });
	return browser || system || appName(device.platform);
}

function appName(platform: string): string {
	switch (platform) {
		case "desktop":
			return m.device_app_desktop();
		case "extension":
			return m.device_app_extension();
		// The Server calls every phone so.
		case "mobile":
			return m.device_app_mobile();
		default:
			return m.device_app_browser();
	}
}

export const lastUsed = ({
	lastActiveAt,
}: Pick<Device, "lastActiveAt">): string =>
	ago(lastActiveAt) ?? m.time_just_now();

const conjunction = (words: readonly string[]) =>
	new Intl.ListFormat(getLocale(), { type: "conjunction" }).format(words);

/** With more of them the closed row names one and counts the others. */
const MOST_IN_ROW = 2;

/** For the closed row: "iPhone 16 12 minutes ago and workshop PC 3 days ago". */
export function othersInRow(others: readonly Device[]): string {
	const [first, ...more] = others;
	return conjunction(
		first && others.length > MOST_IN_ROW
			? [nameOfDevice(first), m.devices_more({ count: more.length })]
			: others.map((device) =>
					m.device_when({
						name: nameOfDevice(device),
						when: lastUsed(device),
					}),
				),
	);
}

/** Each name once: "iPhone 16, Chrome on macOS (3 times) and 2 more". */
export function deviceNames(devices: readonly Device[]): string {
	const counts = new Map<string, number>();
	for (const name of devices.map(nameOfDevice))
		counts.set(name, (counts.get(name) ?? 0) + 1);
	const words = [...counts].map(([name, count]) =>
		count === 1 ? name : m.device_several({ name, count }),
	);
	return conjunction(
		words.length <= 5
			? words
			: [...words.slice(0, 4), m.devices_more({ count: words.length - 4 })],
	);
}

/** This one first, then what was used last. */
export const sortDevices = (devices: readonly Device[]): Device[] =>
	[...devices].sort(
		(a, b) =>
			Number(b.isCurrentSession) - Number(a.isCurrentSession) ||
			Date.parse(b.lastActiveAt) - Date.parse(a.lastActiveAt),
	);

/** Nobody, as long as the Server has not said it. */
export function useOtherDevices(): Device[] {
	const read = useRuntimeDeviceSessions();
	return read.status === "ready"
		? sortDevices(read.data).filter(({ isCurrentSession }) => !isCurrentSession)
		: [];
}
