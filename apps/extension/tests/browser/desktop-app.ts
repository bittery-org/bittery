/** The desktop app without its window, and the native host that the browser starts for it. */

import { type ChildProcess, execFileSync, spawn } from "node:child_process";
import { chmodSync, copyFileSync, mkdirSync } from "node:fs";
import path from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";

const crate = fileURLToPath(
	new URL("../../../desktop/src-tauri", import.meta.url),
);

export interface Person {
	serverUrl: string;
	email: string;
	masterPassword: string;
	secretKey: string;
}

/** Where a browser looks for the entry that the app writes. */
export const browserData = (home: string) =>
	path.join(
		home,
		process.platform === "darwin"
			? "Library/Application Support/Google/Chrome"
			: ".config/google-chrome",
	);

/** Puts both programs beside each other, as in a package. Each accepts only the other one there. */
export function buildDesktopApp(home: string): string {
	const cargo = (...args: string[]) =>
		execFileSync("cargo", [...args, "--message-format=json"], {
			cwd: crate,
			encoding: "utf8",
			maxBuffer: 1 << 28,
			stdio: ["ignore", "pipe", "ignore"],
		})
			.split("\n")
			.filter((line) => line.startsWith("{"))
			.map((line) => JSON.parse(line));
	const built = [
		...cargo("build", "--bin", "bittery-native-host"),
		...cargo("test", "--lib", "--no-run"),
	];
	const programOf = (name: string, isTest: boolean): string =>
		built.find(
			(it) =>
				it.executable && it.target.name === name && it.profile.test === isTest,
		).executable;
	const folder = path.join(home, "app");
	mkdirSync(folder, { recursive: true });
	const app = path.join(folder, "bittery");
	copyFileSync(programOf("bittery_lib", true), app);
	const host = path.join(folder, "bittery-native-host");
	copyFileSync(programOf("bittery-native-host", false), host);
	for (const program of [app, host]) chmodSync(program, 0o755);
	return app;
}

export class DesktopApp {
	readonly said: string[] = [];
	readonly #process: ChildProcess;

	constructor(program: string, home: string, person: Person) {
		const test = "browsers::acceptance::the_app_for_the_browser_test";
		this.#process = spawn(
			program,
			[test, "--exact", "--ignored", "--nocapture"],
			{
				env: {
					...process.env,
					HOME: home,
					BITTERY_BROWSER_TEST_PERSON: JSON.stringify(person),
				},
				stdio: ["pipe", "pipe", "inherit"],
			},
		);
		const { stdout } = this.#process;
		if (stdout)
			createInterface(stdout).on("line", (line) => this.said.push(line));
	}

	/** What the person does in the app: lock, unlock, off, on, or look. */
	tell(order: string): void {
		this.#process.stdin?.write(`${order}\n`);
	}

	/** Without a word, as after a crash. */
	async kill(): Promise<void> {
		const { exitCode, signalCode } = this.#process;
		if (exitCode !== null || signalCode !== null) return;
		const ended = new Promise((resolve) => this.#process.once("exit", resolve));
		this.#process.kill("SIGKILL");
		await ended;
	}
}
