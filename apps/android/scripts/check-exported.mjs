// What other apps can start. Libraries bring their own parts along, so the finished manifest of a release counts.
import { readFileSync } from "node:fs";

const EXPECTED = [
	"activity com.bittery.mobile.MainActivity",
	// Only Android itself and the tools of a developer have these permissions.
	"receiver androidx.profileinstaller.ProfileInstallReceiver android.permission.DUMP",
	"service com.bittery.mobile.autofill.FillService android.permission.BIND_AUTOFILL_SERVICE",
	"service com.bittery.mobile.passkeys.PasskeyService android.permission.BIND_CREDENTIAL_PROVIDER_SERVICE",
];

const manifest = readFileSync(
	new URL(
		"../app/build/intermediates/merged_manifests/release/processReleaseManifest/AndroidManifest.xml",
		import.meta.url,
	),
	"utf8",
);
const parts = manifest.matchAll(
	/<(activity|activity-alias|service|receiver|provider)\s([^>]*)>/g,
);
const found = [...parts]
	.map(([, kind, attributes]) => ({
		kind,
		read: (name) =>
			attributes.match(new RegExp(`android:${name}="([^"]*)"`))?.[1],
	}))
	.filter(({ read }) => read("exported") === "true")
	.map(({ kind, read }) =>
		[kind, read("name"), read("permission")].filter(Boolean).join(" "),
	)
	.sort();
if (found.join("\n") !== EXPECTED.join("\n"))
	throw new Error(`Other apps can start:\n${found.join("\n")}`);
console.log(`Other apps can start ${found.length} parts, as expected`);
