// Fetches the browsers whose word about the open website counts, with the certificates that sign them. It
// is the list of Google Password Manager. Run it before a release and read what has changed.
import { writeFileSync } from "node:fs";

const SOURCE = "https://www.gstatic.com/gpm-passkeys-privileged-apps/apps.json";
const TARGET = new URL(
	"../app/src/main/res/raw/browsers.json",
	import.meta.url,
);

const response = await fetch(SOURCE);
if (!response.ok) throw new Error(`${SOURCE} answered ${response.status}`);
const { apps } = await response.json();
const kept = apps
	.filter(({ type }) => type === "android")
	.map(({ type, info }) => ({
		type,
		info: {
			package_name: info.package_name,
			// Anybody can sign with the keys of a test build of Android.
			signatures: info.signatures
				.filter(({ build }) => build !== "userdebug")
				.map(({ build, cert_fingerprint_sha256 }) => ({
					build,
					cert_fingerprint_sha256,
				})),
		},
	}))
	.filter(({ info }) => info.signatures.length > 0)
	// A build for testing is no browser that somebody uses, and its key is not kept like that of a release.
	.filter(({ info }) => !info.package_name.endsWith(".debug"))
	.sort((one, other) =>
		one.info.package_name < other.info.package_name ? -1 : 1,
	);
const fingerprint = /^([0-9A-F]{2}:){31}[0-9A-F]{2}$/;
const isWhole = kept.every(({ info }) =>
	info.signatures.every((it) => fingerprint.test(it.cert_fingerprint_sha256)),
);
if (
	kept.length < 20 ||
	!isWhole ||
	!kept.some(({ info }) => info.package_name === "com.android.chrome")
)
	throw new Error(`${SOURCE} is not the list`);
writeFileSync(TARGET, `${JSON.stringify({ apps: kept }, null, "\t")}\n`);
console.log(`${kept.length} browsers`);
