// Fetches the current Public Suffix List for Core, without its comments. Run it before a release.
import { writeFileSync } from "node:fs";

const SOURCE = "https://publicsuffix.org/list/public_suffix_list.dat";
const TARGET = new URL(
	"../crates/bittery-client-core/src/websites/public_suffix_list.dat",
	import.meta.url,
);

const response = await fetch(SOURCE);
if (!response.ok) throw new Error(`${SOURCE} answered ${response.status}`);
const lines = (await response.text()).split("\n").map((line) => line.trim());
const version = lines.find((line) => line.startsWith("// VERSION"));
if (
	version === undefined ||
	!lines.includes("// ===BEGIN PRIVATE DOMAINS===") ||
	lines.length < 10_000
)
	throw new Error(`${SOURCE} is not the list`);
// The markers stay, because they tell the private part from the rest.
const rules = lines.filter(
	(line) => line !== "" && (!line.startsWith("//") || line.includes("===")),
);
writeFileSync(
	TARGET,
	`${[
		"// This Source Code Form is subject to the terms of the Mozilla Public",
		"// License, v. 2.0. If a copy of the MPL was not distributed with this",
		"// file, You can obtain one at https://mozilla.org/MPL/2.0/.",
		"//",
		`// The rules of ${SOURCE} without their comments.`,
		version,
		...rules,
	].join("\n")}\n`,
);
console.log(`${rules.length} rules, ${version.slice(3)}`);
