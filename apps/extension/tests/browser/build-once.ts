import { execFileSync } from "node:child_process";
import { build } from "vite";
import config from "./vite.config";

/** Before the first file: the Extension, and the Server unless somebody has built it already. */
export default async function buildOnce(): Promise<void> {
	await build({ ...config, configFile: false, logLevel: "warn" });
	if (process.env.E2E_SERVER_BINARIES_READY === "1") return;
	const manifest = "../server/Cargo.toml";
	const programs = ["--bin", "bittery-server", "--bin", "migrate"];
	execFileSync("cargo", ["build", "--manifest-path", manifest, ...programs], {
		stdio: "inherit",
	});
	process.env.E2E_SERVER_BINARIES_READY = "1";
}
