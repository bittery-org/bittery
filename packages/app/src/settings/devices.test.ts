import { expect, test } from "bun:test";
import { overwriteGetLocale } from "@bittery/i18n/paraglide/runtime";
import {
	type Device,
	deviceNames,
	nameOfDevice,
	othersInRow,
	softwareOf,
	sortDevices,
} from "./devices";
import { ago } from "./setting-dates";

const MINUTE = 60_000;
const device = (deviceName: string | null, minutesAgo = 0): Device => ({
	id: `${deviceName} ${minutesAgo}`,
	deviceName,
	browserName: "Firefox",
	browserVersion: "134.0.2",
	osName: "Windows",
	osVersion: "10",
	platform: "web",
	ipAddress: null,
	isCurrentSession: false,
	createdAt: "2026-12-01T10:00:00Z",
	lastActiveAt: new Date(Date.now() - minutesAgo * MINUTE).toISOString(),
});

test("a phone has a name in the language of the page", () => {
	overwriteGetLocale(() => "de");
	const name = nameOfDevice({
		deviceName: "Bittery on Android 16",
		browserName: null,
		osName: "Android",
	});
	overwriteGetLocale(() => "en");
	expect(name).toBe("Bittery auf Android 16");
});

test("the closed row names two devices, or one and how many more", () => {
	const [phone, desk] = [device("iPhone 16", 12), device("Workshop", 4320)];
	expect(othersInRow([phone, desk])).toBe(
		"iPhone 16 12 minutes ago and Workshop 3 days ago",
	);
	expect(othersInRow([phone, desk, desk, desk])).toBe("iPhone 16 and 3 more");
});

test("a name that several devices have stands there once", () => {
	const firefox = device("Firefox on Windows");
	expect(deviceNames([firefox, device("iPhone 16"), firefox])).toBe(
		"Firefox on Windows (2 times) and iPhone 16",
	);
	expect(deviceNames([..."abcdefg"].map((name) => device(name)))).toBe(
		"a, b, c, d, and 3 more",
	);
});

test("a device has its own name, and says what it runs on", () => {
	expect(nameOfDevice(device(null))).toBe("Device without a name");
	expect(softwareOf(device("Workshop"))).toBe("Firefox 134 on Windows");
	const app = { ...device("Mac"), browserName: null, platform: "desktop" };
	expect(softwareOf({ ...app, osName: null })).toBe("Desktop app");
});

test("this device comes first, then what was used last", () => {
	const here = { ...device("here", 90), isCurrentSession: true };
	const names = sortDevices([device("old", 60), device("new", 1), here]);
	expect(names.map(nameOfDevice)).toEqual(["here", "new", "old"]);
	expect(ago(new Date().toISOString())).toBeNull();
});
