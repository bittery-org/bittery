import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import {
	chmodSync,
	cpSync,
	existsSync,
	mkdirSync,
	mkdtempSync,
	readdirSync,
	readFileSync,
	rmSync,
	writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test, { after } from "node:test";

// Breaks off backup, update and restore at each of their steps: with Ctrl+C, with `kill`, and as it happens
// when the connection to the computer is lost, with a terminal (HUP) and without one (PIPE). Docker is a stand-in that remembers what runs.

const repositoryRoot = resolve(import.meta.dirname, "../..");
const FILES = [".env", "Caddyfile", "docker-compose.yml", "bittery"];

/**
 * Stands in for `docker` and `mv`. Each call is a step, and the one with the number BREAK_AT is broken off.
 * Whoever presses Ctrl+C does so again and again until the script ends.
 */
const STEP = `#!/bin/sh
echo x >> "$STATE/steps"
step="$(wc -l < "$STATE/steps")"
here() { [ "$step" -eq "\${BREAK_AT:-0}" ] || { [ "$BREAK_WITH" = INT ] && [ "$step" -gt "$BREAK_AT" ]; }; }
break_off() {
  [ -e "$STATE/broken" ] || echo "\${0##*/} $*" > "$STATE/broken"
  case "$BREAK_WITH" in
    # Docker listens to Ctrl+C also where the script does not, if it reaches it: everything in the same group
    # of processes gets it.
    INT) [ "\${0##*/}" = mv ] || trap '' INT; kill -INT -- "-$SCRIPT"
      [ "\${0##*/}" = mv ] || [ "$(perl -e 'print getpgrp')" != "$SCRIPT" ] || exit 130 ;;
    HUP) kill -HUP -- "-$SCRIPT" ;;
    TERM) kill -TERM "$SCRIPT" ;;
    PIPE) kill -KILL "$(cat "$STATE/reader")"; /bin/sleep 0.1 ;;
  esac
}
# Whatever stops has stopped, also when nobody waited for it.
case "$*" in *" stop") rm -f "$STATE/running" ;; esac
if here; then break_off "$@"; fi
if [ "\${0##*/}" = mv ]; then PATH="$REAL_PATH" exec mv "$@"; fi
# Docker Compose tells how far it is, and ends at a word that nobody reads.
case "$*" in *" stop"|*" up "*|*" restart "*|*" create "*)
  (echo "Container at work" >&2 2>/dev/null) || exit 141 ;;
esac

env=.env before=""
for each in "$@"; do [ "$before" = --env-file ] && env="$each"; before="$each"; done
setting() { sed -n "s/^$1=//p" "$env"; }
case "$*" in
  *healthz*|*nginx-health*|*8080*) [ -f "$STATE/running" ] ;;
  *registration-status*) [ -f "$STATE/running" ] && echo '{"allowPublicSignup":true}' ;;
  *"config --services") printf 'caddy\\nserver\\nweb\\npostgres\\nstorage\\n' ;;
  *"config --format json") echo '{"name":"bittery","services":{"server":{"environment":{}}}}' ;;
  *" config") echo "name: bittery" ;;
  "volume ls"*) echo bittery_storage_data ;;
  *printenv*) echo "postgresql://bittery@postgres/bittery" ;;
  *ON_ERROR_STOP=1\\ --username*) setting DB_PASSWORD > "$STATE/password" ;;
  *pg_dump*) echo "-- PostgreSQL database dump complete" ;;
  *"tar -cf -"*)
    parts="$(printf '%s\\n' "$@" | sed -n 's|:/bittery:ro$||p')"
    tar -cf - -C "\${parts%/bittery}" bittery -C "$STATE" data ;;
  *"--file -"*) if tail -n 1 | grep -q 'COMMIT;'; then echo backup > "$STATE/database"; fi ;;
  *" up -d")
    # With another password the Server does not get into the database.
    if [ "$(setting DB_PASSWORD)" = "$(cat "$STATE/password")" ]; then
      setting BITTERY_RELEASE > "$STATE/running"
    fi ;;
  *) cat > /dev/null ;;
esac
`;
const CURL = `#!/bin/sh
for each in "$@"; do case "$each" in
  *registration-status) [ -f "$STATE/running" ] && echo '{"code":"SERVER_CLOSED"}'; exit 0 ;;
esac; done
while [ "$1" != -o ]; do from="$1"; shift; done
cat "$REPOSITORY/deploy/docker/$(basename "$from")" > "$2"
`;

const place = mkdtempSync(join(tmpdir(), "bittery-interrupted-"));
after(() => rmSync(place, { recursive: true, force: true }));

const settings = (release, password) =>
	`DOMAIN=bittery.example.com\nBITTERY_RELEASE=${release}\nDB_PASSWORD=${password}\n`;

/** An installation of 0.7.0 that runs, and beside it a backup of 0.6.0 with another password. */
const installed = join(place, "installed");
const programs = join(place, "bin");
mkdirSync(programs);
for (const folder of ["state/data", "bittery", "backup/bittery"])
	mkdirSync(join(installed, folder), { recursive: true });
for (const [name, text] of [
	["docker", STEP],
	["mv", STEP],
	["curl", CURL],
	["sleep", "#!/bin/sh\n"],
]) {
	writeFileSync(join(programs, name), text);
	chmodSync(join(programs, name), 0o755);
}
for (const folder of ["bittery", "backup/bittery"])
	for (const name of FILES.slice(1))
		cpSync(
			join(repositoryRoot, "deploy/docker", name),
			join(installed, folder, name),
		);
writeFileSync(join(installed, "bittery/.env"), settings("0.7.0", "now"));
writeFileSync(join(installed, "backup/bittery/.env"), settings("0.6.0", "old"));
writeFileSync(
	join(installed, "backup/bittery/database.sql"),
	"-- PostgreSQL database dump complete\n",
);
writeFileSync(join(installed, "state/data/file"), "");
writeFileSync(join(installed, "state/running"), "0.7.0\n");
writeFileSync(join(installed, "state/password"), "now\n");
writeFileSync(join(installed, "state/database"), "now\n");
const packed = spawnSync(
	"tar",
	[
		...["-cf", join(installed, "backup.tar"), "-C", join(installed, "backup")],
		...["bittery", "-C", join(installed, "state"), "data"],
	],
	{ encoding: "utf8" },
);
assert.equal(packed.status, 0, packed.stderr);

let runs = 0;
async function run(command, breakAt, breakWith) {
	const folder = join(place, `run-${runs++}`);
	cpSync(installed, folder, { recursive: true });
	const at = (...names) => join(folder, ...names);
	// Its own number is the one of its group, so that the stand-in can reach everything that belongs to it.
	const script = `export SCRIPT=$$
exec > >(sh -c 'echo $$ > "$STATE/reader"; exec cat') 2>&1
until [ -s "$STATE/reader" ]; do /bin/sleep 0.01; done
exec ./bittery "$@"`;
	const child = spawn("bash", ["-c", script, "bash", ...command], {
		cwd: at("bittery"),
		detached: true,
		timeout: 60_000,
		stdio: ["ignore", "pipe", "inherit"],
		env: {
			HOME: folder,
			TMPDIR: place,
			PATH: `${programs}:${process.env.PATH}`,
			REAL_PATH: process.env.PATH,
			REPOSITORY: repositoryRoot,
			STATE: at("state"),
			BREAK_AT: String(breakAt),
			BREAK_WITH: breakWith,
		},
	});
	let said = "";
	child.stdout.on("data", (text) => {
		said += text;
	});
	const status = await new Promise((done) => {
		child.on("close", (code, signal) => done(signal ?? code));
	});
	const read = (...names) =>
		existsSync(at(...names)) ? readFileSync(at(...names), "utf8") : "";
	const backups = at("bittery/backups");
	const result = {
		status,
		said,
		steps: read("state/steps").split("\n").length - 1,
		brokenAt: read("state/broken").trim(),
		running: read("state/running").trim(),
		database: read("state/database").trim(),
		env: read("bittery/.env"),
		backups: existsSync(backups) ? readdirSync(backups).length : 0,
		left: readdirSync(at("bittery")).filter((it) => it.startsWith(".bittery-")),
	};
	rmSync(folder, { recursive: true, force: true });
	return result;
}

/** What is wrong after a run that was broken off, or nothing. */
function problem(command, how, it) {
	if (it.brokenAt === "") return "it was never broken off";
	const release = /^BITTERY_RELEASE=(.*)$/m.exec(it.env)?.[1];
	const isRunning = it.running !== "" && it.running === release;
	if (!isRunning)
		return `Bittery does not run (${it.running || "stopped"}, .env ${release})`;
	const last = it.said.trim().split("\n").at(-1);
	if (["INT", "TERM"].includes(how) && /One moment|at work/.test(last))
		return "it does not say how it ended";
	if (it.left.length > 0) return `${it.left} is left`;
	if (/There is no backup/.test(it.said) && it.backups > 0)
		return "there is a backup, and it says that there is none";
	if (command === "restore") {
		const isRestored = it.database === "backup";
		if (isRestored && /nothing has changed/.test(it.said))
			return "the database is restored, and it says that nothing has changed";
		if (isRunning && isRestored !== (release === "0.6.0"))
			return `the database is the one of ${it.database}, and ${release} runs`;
	}
	return undefined;
}

const AT_THE_SAME_TIME = 6;
for (const [command, ...rest] of [
	["backup"],
	["update", "0.8.0"],
	["restore", "../backup.tar", "--yes"],
])
	test(`${command} leaves nothing standing still, wherever it is broken off`, async () => {
		const whole = await run([command, ...rest], 0, "");
		assert.equal(whole.status, 0, whole.said);
		const breaks = ["INT", "TERM", "HUP", "PIPE"].flatMap((how) =>
			Array.from({ length: whole.steps }, (_, step) => [how, step + 1]),
		);
		const problems = [];
		const next = async () => {
			for (let it = breaks.shift(); it; it = breaks.shift()) {
				const [how, step] = it;
				const result = await run([command, ...rest], step, how);
				const found = problem(command, how, result);
				const where = result.brokenAt.replaceAll(place, "").slice(0, 110);
				if (found) problems.push(`${how} at ${step}, ${where}: ${found}`);
			}
		};
		await Promise.all(Array.from({ length: AT_THE_SAME_TIME }, next));
		assert.deepEqual(problems, []);
	});
