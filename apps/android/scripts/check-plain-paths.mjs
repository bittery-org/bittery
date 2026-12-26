// Whoever gets the app must not read in it where it was built, and so the name of whoever built it.
import { execFileSync } from "node:child_process";
import { homedir } from "node:os";

const apks = process.argv.slice(2);
if (apks.length === 0) throw new Error("Name at least one APK");
const home = `${homedir()}/`;
for (const apk of apks) {
	const files = execFileSync("unzip", ["-Z1", apk], { encoding: "utf8" });
	const found = files
		.split("\n")
		.filter((name) => name && !name.endsWith("/"))
		.filter((name) =>
			execFileSync("unzip", ["-p", apk, name.replace(/[[\]*?\\]/g, "\\$&")], {
				maxBuffer: 2 ** 30,
			}).includes(home),
		);
	if (found.length > 0)
		throw new Error(`${apk} names a folder of this computer: ${found}`);
	console.log(`${apk} names no folder of this computer`);
}
