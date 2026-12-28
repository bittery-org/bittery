import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
	chmodSync,
	existsSync,
	mkdirSync,
	mkdtempSync,
	readdirSync,
	readFileSync,
	realpathSync,
	renameSync,
	rmSync,
	statSync,
	symlinkSync,
	writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import test from "node:test";

const repositoryRoot = resolve(import.meta.dirname, "..");
const read = (path) => readFileSync(resolve(repositoryRoot, path), "utf8");

for (const path of ["deploy/docker/Caddyfile", "deploy/railway/Caddyfile"]) {
	test(`${path} routes only the REST API and keeps SSE unbuffered`, () => {
		const caddyfile = read(path);
		assert.match(caddyfile, /(handle|path) \/api\/\*/);
		assert.match(caddyfile, /handle \/api\/v1\/sync\/events/);
		assert.match(caddyfile, /flush_interval -1/);
		assert.doesNotMatch(caddyfile, /handle \/rpc/);
		assert.doesNotMatch(caddyfile, /handle \/sync\/\*/);
		assert.match(caddyfile, /\/healthz/);
		// Answers with tokens in them are never compressed.
		const compressed = caddyfile.match(/^\s*(encode|@sync) .*$/gm);
		assert.deepEqual(
			compressed?.map((line) => line.trim()),
			[
				"@sync path /api/v1/sync/bootstrap /api/v1/sync/changes",
				"encode @sync zstd gzip",
			],
		);
	});
}

test("recommended Compose deployment pins server and web as one release", () => {
	const compose = read("deploy/docker/docker-compose.yml");
	const pinnedImages = compose.match(
		/ghcr\.io\/bittery-org\/bittery-(?:server|web):\$\{BITTERY_RELEASE:[^}]+\}/g,
	);
	assert.equal(pinnedImages?.length, 2);
	assert.doesNotMatch(compose, /bittery-(?:server|web):latest/);
	assert.doesNotMatch(compose, /image: .*:latest/);
	// Storage without credentials would fall back to the image's published defaults.
	assert.match(compose, /\$\$\{MINIO_ROOT_USER:\?/);
	assert.match(compose, /\$\$\{MINIO_ROOT_PASSWORD:\?/);
});

test("both images build with the Rust version of rust-toolchain.toml, from bases that cannot change", () => {
	const version = read("rust-toolchain.toml").match(/channel = "([^"]+)"/)?.[1];
	for (const name of ["server", "web"]) {
		const dockerfile = read(`apps/${name}/Dockerfile`);
		assert.match(dockerfile, new RegExp(`^FROM rust:${version}-`, "m"), name);
		for (const [, base] of dockerfile.matchAll(/^FROM (\S+:\S+)/gm))
			assert.match(base, /@sha256:[0-9a-f]{64}$/, name);
		assert.doesNotMatch(dockerfile, /curl .*\| *sh/, name);
	}
});

test("the one container is made of the two images and takes PostgreSQL from its signed packages", () => {
	const dockerfile = read("deploy/container/Dockerfile");
	const bases = [...dockerfile.matchAll(/^FROM (\S+)/gm)].map(([, it]) => it);
	assert.deepEqual(bases, ["${WEB}", "${SERVER}"]);
	assert.doesNotMatch(
		dockerfile,
		/curl|deb.* http:|trusted=yes|unauthenticated/i,
	);
	assert.match(dockerfile, /signed-by=\/usr\/share\/keyrings\/postgresql\.asc/);
	// Nobody works as root in it.
	assert.equal(dockerfile.match(/^USER .*$/gm).at(-1), "USER 10001:10001");
	// The database in the folder and the programs for it are of the same version, and a new one needs a way there.
	assert.match(dockerfile, /postgresql-18 /);
	assert.match(dockerfile, /\/usr\/lib\/postgresql\/18\/bin/);
});

test("installer persists the exact coordinated release", () => {
	const installer = read("deploy/install.sh");
	assert.match(installer, /--release/);
	assert.match(installer, /BITTERY_RELEASE=\$\{BITTERY_RELEASE\}/);
	assert.match(installer, /\/v\$\{BITTERY_RELEASE\}/);
});

test("the first process of a database is not Postgres, which ends for a late health check", () => {
	for (const path of [
		"deploy/docker/docker-compose.yml",
		"apps/server/docker-compose.yml",
	]) {
		const database = read(path).split(/^ {2}postgres:$/m)[1];
		assert.match(database.split(/^ {2}\w+:$/m)[0], /^ {4}init: true$/m, path);
	}
});

test("the Compose server counts sign-ins for each address behind its Caddy", () => {
	const compose = read("deploy/docker/docker-compose.yml");
	assert.match(compose, /TRUST_PROXY_MODE=\$\{TRUST_PROXY_MODE:-forwarded\}/);
	const server = compose.split(/^ {2}server:$/m)[1].split(/^ {2}\w+:$/m)[0];
	assert.doesNotMatch(server, /^ {4}ports:/m);
});

// A terminal for stdout and stderr, with the script itself on stdin as in curl … | bash.
// Never supply answers. Waiting for one must fail the test.
const IN_A_TERMINAL = `
import os, pty, sys
pid, terminal = pty.fork()
if pid == 0:
    os.execvp("bash", ["bash", "-c", 'cat "$0" | bash -s -- "$@"', *sys.argv[1:]])
try:
    while data := os.read(terminal, 4096):
        os.write(1, data)
except OSError: pass
sys.exit(os.waitstatus_to_exitcode(os.waitpid(pid, 0)[1]))
`;
const installer = resolve(repositoryRoot, "deploy/install.sh");
const inTerminal =
	(...flags) =>
	(_, options) =>
		spawnSync("python3", ["-c", IN_A_TERMINAL, installer, ...flags], {
			...options,
			timeout: 30_000,
		});
const ip = "192.168.1.20";
const pairing = `https://${ip}:3000/open#test-test-test-test-test?pin=${"ab".repeat(32)}`;
const interfaces = `1: lo    inet 127.0.0.1/8 scope host lo
2: docker0    inet 172.17.0.1/16 scope global docker0
3: br-123456abcdef    inet 172.18.0.1/16 scope global br-123456abcdef
4: eth0    inet ${ip}/24 scope global eth0`;
const container = "c".repeat(64);
const DOCKER = `#!/bin/sh
echo "$@" >> "$DOCKER_LOG"
if [ -e "$DOCKER_LOG.failed" ] && [ -n "$PARTIAL" ]; then
  if [ "$PARTIAL" = offline ]; then exit 1; fi
  VOLUMES=fresh_postgres_data
  NETWORKS=fresh_default
  if [ "$PARTIAL" = container ]; then CONTAINERS=postgres; fi
fi
case "$*" in
  *"$DOCKER_FAILS_AT"*) touch "$DOCKER_LOG.failed"; exit 1 ;;
  "context inspect"*) echo "$ENDPOINT" ;;
  "container ls --no-trunc "*"label=org.bittery.install=$MARKER"*) echo "$INSTALLED_ID" ;;
  "container ls"*"project.working_dir"*) if [ "$CONTAINERS" = postgres ]; then echo "dir=\${OWNER:-$PWD}"; else echo "$CONTAINERS"; fi ;;
  "container ls"*) if [ -e "$DOCKER_LOG.occupied" ]; then echo another; else echo "$CONTAINERS"; fi ;;
  "compose "*" pull"|"compose pull") if [ "$OCCUPIED_DURING_PULL" = yes ]; then touch "$DOCKER_LOG.occupied"; fi ;;
  "volume ls"*) echo "$VOLUMES" ;;
  "network ls"*) echo "$NETWORKS" ;;
  "volume create"*) echo "$*" | sed 's/.*org.bittery.install=\\([^ ]*\\).*/\\1/' > "$DOCKER_LOG.label" ;;
  "volume inspect"*"CreatedAt"*) echo "$VOLUMES $CREATED" ;;
  "volume inspect"*) if [ "$RACED" = yes ]; then echo another; elif [ -n "$MARKER" ]; then echo "$MARKER"; else cat "$DOCKER_LOG.label"; fi ;;
  "run --detach "*) echo "${container}" ;;
  "inspect "*) if [ -e "$DOCKER_LOG.started" ]; then echo "$STATE"; else touch "$DOCKER_LOG.started"; echo 'running starting'; fi ;;
  "exec ${container} "*"bittery address"*) printf '\\033[30;47mPRIVATE_QR\\033[0m\\n'; echo "$PAIRING" ;;
  *registration-status*) echo '{"allowPublicSignup":true}' ;;
  *"config --services") printf 'caddy\\nserver\\nweb\\npostgres\\n' ;;
  "compose "*" config"|"compose "*" config --format json"|"compose config --format json"|"compose config")
    if [ -n "$CONFIG_PATH" ]; then
      exec env -i PATH="$CONFIG_PATH" HOME="$CONFIG_HOME" PWD="$PWD" COMPOSE_PROJECT_NAME="$COMPOSE_PROJECT_NAME" docker "$@"
    fi
    case "$*" in
      *"config --format json") echo '{"name":"bittery","services":{"server":{"environment":{}}}}' ;;
      *) echo "name: bittery" ;;
    esac ;;
  *config) echo "name: bittery" ;;
  *printenv*) echo "postgresql://bittery@postgres/bittery" ;;
  *pg_dump*) echo "-- PostgreSQL database dump complete" ;;
esac
exit 0
`;

/** Downloads come from this checkout. A knock hears what the test says. */
const CURL = `#!/bin/sh
for each in "$@"; do case "$each" in
  */healthz) echo "$@" >> "$DOCKER_LOG"; echo "$HTTP_STATUS"; exit "$VERIFY" ;;
  *registration-status) echo "$KNOCKED"; exit 0;;
  */releases/latest) echo "https://github.com/bittery-org/bittery/releases/tag/v$LATEST"; exit 0;;
  *"/v$NEVER_RELEASED/"*) exit 22;;
esac; done
while [ "$1" != -o ]; do from="$1"; shift; done
if [ "$(basename "$from")" = "$FAILED_DOWNLOAD" ]; then echo partial > "$2"; exit 22; fi
cat "${repositoryRoot}/deploy/docker/$(basename "$from")" > "$2"
case "$from" in *"/v$CHANGED_IN/"*/Caddyfile) echo "# new" >> "$2";; esac
`;
const CLOSED = '{"code":"SERVER_CLOSED"}';

/** Runs the installer in a directory of its own and hands it to `look` while everything is still there. */
function install(
	run,
	look,
	{
		knocked = CLOSED,
		failsAt = "nothing fails",
		expectedStatus = 0,
		env = {},
	} = {},
) {
	const directory = mkdtempSync(join(tmpdir(), "bittery-install-"));
	try {
		for (const [name, text] of [
			["docker", DOCKER],
			["curl", CURL],
			["ip", '#!/bin/sh\necho "$INTERFACES"\n'],
			["ss", '#!/bin/sh\necho "$LISTENERS"\n'],
			// Nobody waits in a test.
			["sleep", "#!/bin/sh\n"],
		]) {
			writeFileSync(join(directory, name), text);
			chmodSync(join(directory, name), 0o755);
		}
		const target = join(directory, "bittery");
		const options = {
			env: {
				PATH: `${directory}:${process.env.PATH}`,
				KNOCKED: knocked,
				DOCKER_LOG: join(directory, "docker.log"),
				// The release whose Caddyfile is another one.
				CHANGED_IN: "0.8.0",
				NEVER_RELEASED: "0.9.0",
				DOCKER_FAILS_AT: failsAt,
				INTERFACES: interfaces,
				LISTENERS: "",
				CONTAINERS: "",
				VOLUMES: "",
				NETWORKS: "",
				CONFIG_PATH: "",
				CONFIG_HOME: process.env.HOME,
				STATE: "running healthy",
				PAIRING: pairing,
				ENDPOINT: "unix:///var/run/docker.sock",
				LATEST: "0.6.0",
				VERIFY: "0",
				HTTP_STATUS: "200",
				HOME: directory,
				DOCKER_HOST: "",
				...env,
			},
			cwd: directory,
			// It starts hundreds of small programs, and that takes long on a busy computer.
			timeout: 60_000,
			encoding: "utf8",
		};
		const { status, stdout, stderr, error } = run(target, options);
		assert.ifError(error);
		assert.equal(status, expectedStatus, stderr);
		look({
			target,
			stdout,
			read: (name) => readFileSync(join(target, name), "utf8"),
			stderr,
			bittery: (...args) => spawnSync(join(target, "bittery"), args, options),
			withEnvironment: (env, ...args) =>
				spawnSync(join(target, "bittery"), args, {
					...options,
					env: { ...options.env, ...env },
				}),
			confirmRestore: (archive, env, input) =>
				spawnSync(join(target, "bittery"), ["restore", archive], {
					...options,
					input,
					env: { ...options.env, ...env },
				}),
			restoreAt(directory, archive, env) {
				mkdirSync(directory, { recursive: true });
				const unpack = spawnSync("tar", [
					"-xf",
					archive,
					"-C",
					directory,
					"--strip-components=1",
					"bittery/bittery",
				]);
				assert.equal(unpack.status, 0);
				return spawnSync("./bittery", ["restore", archive, "--yes"], {
					...options,
					cwd: directory,
					env: { ...options.env, CONFIG_PATH: process.env.PATH, ...env },
				});
			},
			/** Docker fails at every call with these words from now on. */
			failAt: (words) => {
				options.env.DOCKER_FAILS_AT = words;
			},
			/** A knock hears this from now on. */
			hear: (answer) => {
				options.env.KNOCKED = answer;
			},
			again: () => run(target, options),
			docker: () =>
				existsSync(options.env.DOCKER_LOG)
					? readFileSync(options.env.DOCKER_LOG, "utf8")
					: "",
		});
	} finally {
		rmSync(directory, { recursive: true, force: true });
	}
}

const installWith =
	(domain, ...flags) =>
	(target, options) =>
		spawnSync(
			"bash",
			[
				resolve(repositoryRoot, "deploy/install.sh"),
				...["--domain", domain, ...flags],
				...["--release", "0.6.0", "--install-dir", target],
			],
			{ ...options, input: "", detached: true },
		);
const withoutQuestions = installWith("bittery.example.com");

test("the piped installer starts one private container and shows its verified code in the terminal", () => {
	install(
		inTerminal(),
		({ docker, stdout, target }) => {
			const log = docker();
			assert.equal(existsSync(target), false);
			assert.doesNotMatch(
				log,
				/compose|:latest|0\.0\.0\.0|127\.0\.0\.1|test-test/,
			);
			assert.match(log, /^pull ghcr\.io\/bittery-org\/bittery:0\.7\.1$/m);
			const run = log.split("\n").find((line) => line.startsWith("run "));
			assert.ok(run.endsWith(" ghcr.io/bittery-org/bittery:0.7.1"));
			assert.ok(run.includes("--name bittery "));
			assert.ok(run.includes("--restart unless-stopped "));
			assert.ok(run.includes("--volume bittery:/data "));
			assert.ok(run.includes(`--env BITTERY_HTTPS_URL=https://${ip}:3000 `));
			assert.deepEqual(run.match(/--publish \S+/g), [
				`--publish ${ip}:3000:3000`,
			]);
			assert.match(
				log,
				new RegExp(
					`inspect .*${container}\\ninspect .*${container}\\nexec ${container} `,
				),
			);
			assert.ok(
				log.includes(
					`--pinnedpubkey sha256//${Buffer.from("ab".repeat(32), "hex").toString("base64")}`,
				),
			);
			assert.ok(log.includes(`https://${ip}:3000/healthz`));
			assert.ok(stdout.includes(pairing));
			assert.match(stdout, /PRIVATE_QR/);
		},
		{ env: { LATEST: "0.7.1" } },
	);
});

const direct =
	(...flags) =>
	(_, options) =>
		spawnSync("bash", [installer, ...flags], {
			...options,
			input: "",
			detached: true,
		});
const explicit = direct("--release", "v0.7.0");
const twoNetworks = `${interfaces}\n5: wlan0    inet 10.1.2.3/24 scope global wlan0`;

test("an explicit local address selects one network and a pinned release needs no lookup", () => {
	install(
		direct("--host", ip, "--release", "v0.7.0"),
		({ docker, stdout, stderr }) => {
			assert.match(docker(), /--publish 192\.168\.1\.20:3000:3000 /);
			assert.match(docker(), /bittery:0\.7\.0/);
			assert.doesNotMatch(stdout + stderr, /PRIVATE_QR|open#|pin=/);
			assert.match(stdout, /docker exec bittery bittery address/);
		},
		{ env: { INTERFACES: twoNetworks, LATEST: "invalid" } },
	);
});

test("after an interruption --check verifies the installed Server without starting another", () => {
	const installed = {
		MARKER: "a".repeat(32),
		INSTALLED_ID: container,
		LATEST: "invalid",
	};
	install(
		inTerminal("--check", "--host", ip),
		({ docker, stdout }) => {
			assert.ok(stdout.includes(pairing));
			assert.match(stdout, /PRIVATE_QR/);
			assert.ok(docker().includes(`https://${ip}:3000/healthz`));
			assert.match(docker(), /--pinnedpubkey/);
			assert.doesNotMatch(
				docker(),
				/pull|create|run |stop|start | rm |test-test/,
			);
		},
		{ env: { ...installed, INTERFACES: twoNetworks } },
	);
	for (const env of [
		{ VERIFY: "90" },
		{ INSTALLED_ID: "" },
		{ STATE: "exited unhealthy" },
		{ MARKER: "unknown" },
	]) {
		install(
			inTerminal("--check"),
			({ docker, stdout, stderr }) => {
				assert.doesNotMatch(
					stdout + stderr,
					/PRIVATE_QR|open#|pin=|Bittery is running/,
				);
				assert.doesNotMatch(docker(), /pull|create|run |stop|start | rm /);
				if (!env.VERIFY) assert.doesNotMatch(docker(), /exec /);
			},
			{ expectedStatus: 1, env: { ...installed, ...env } },
		);
	}
});

test("--check explains a missing volume without starting anything", () => {
	install(
		direct("--check"),
		({ docker, stderr }) => {
			assert.match(stderr, /installer volume/);
			assert.doesNotMatch(docker(), /exec |create|run |pull/);
		},
		{ failsAt: "volume inspect", expectedStatus: 1 },
	);
});

test("the Compose fixture refuses inherited projects before cleanup can run", () => {
	const dir = mkdtempSync(join(tmpdir(), "bittery-fixture-"));
	try {
		const docker = join(dir, "docker");
		writeFileSync(docker, '#!/bin/sh\necho "$@" >> "$LOG"\n', { mode: 0o755 });
		const log = join(dir, "commands");
		const run = (env) =>
			spawnSync(
				"/bin/bash",
				[
					"-euc",
					'source "$1"; prepare 90.0.1',
					"fixture",
					join(repositoryRoot, "scripts/self-hosting/place.sh"),
				],
				{
					encoding: "utf8",
					env: {
						PATH: `${dir}:${process.env.PATH}`,
						HOME: dir,
						TMPDIR: dir,
						LOG: log,
						...env,
					},
				},
			);
		for (const name of [
			"COMPOSE_FILE",
			"COMPOSE_PROJECT_NAME",
			"COMPOSE_ENV_FILES",
		]) {
			const result = run({ [name]: "other" });
			assert.equal(result.status, 1);
			assert.match(result.stderr, new RegExp(name));
			assert.equal(existsSync(log), false);
		}
		const clean = run({});
		assert.equal(clean.status, 0, clean.stderr);
		assert.match(
			readFileSync(log, "utf8"),
			/compose .*--project-name bittery-try-[a-z0-9]+ .*--file \S+docker-compose.yml .*down --volumes/,
		);
	} finally {
		rmSync(dir, { recursive: true, force: true });
	}
});

test("the guides cover custom settings before removal and a lost restore record", () => {
	for (const language of ["en", "de"]) {
		const folder = `apps/marketing/src/content/${language}/docs/self-hosting`;
		const [setup, update] = read(`${folder}/one-container.md`).split(
			/^## (?:Update|Aktualisieren)$/m,
		);
		const move = setup.split(
			/^### (?:On a new computer|Auf einem neuen Rechner)$/m,
		)[1];
		assert.ok(
			move.includes("BITTERY_STORAGE_") && move.includes("--env-file"),
			language,
		);
		const beforeRemoval = update.split("docker stop bittery")[0];
		for (const setting of ["--env-file", "DATABASE_URL", "BITTERY_STORAGE_"])
			assert.ok(beforeRemoval.includes(setting), `${language}: ${setting}`);
		assert.ok(read(`${folder}/docker-compose.md`).includes(".bittery-restore"));
	}
});

test("the documented update retains the volume and the label needed by --check", () => {
	for (const language of ["en", "de"]) {
		const guide = read(
			`apps/marketing/src/content/${language}/docs/self-hosting/one-container.md`,
		);
		const update = guide
			.split(/^## (?:Update|Aktualisieren)$/m)[1]
			.split(/^### /m)[0];
		assert.ok(
			update.includes(
				"docker volume inspect --format '{{index .Labels \"org.bittery.install\"}}' bittery",
			),
		);
		assert.ok(update.includes('--label "org.bittery.install=$marker"'));
		assert.ok(update.includes("-v bittery:/data"));
		assert.ok(update.includes("bash -s -- --check"));
		const restart = update.split("```bash\n")[2].split("```")[0];
		const missing = spawnSync(
			"/bin/bash",
			[
				"--noprofile",
				"--norc",
				"-c",
				`
			docker() { [[ "$1 $2" == "volume inspect" ]] || exit 99; }
			${restart}
		`,
			],
			{ encoding: "utf8", env: { PATH: "/no-external-programs" } },
		);
		assert.match(missing.stderr, /manual|manuell/i);
		assert.notEqual(missing.status, 99);
	}
});

test("ambiguous, unknown and non-private hosts never publish a port", () => {
	const noLan = interfaces.split("\n").slice(0, -1).join("\n");
	for (const [addresses, ...args] of [
		[twoNetworks],
		[twoNetworks.replace("10.1.2.3", "203.0.113.7")],
		[interfaces.replace("eth0", "eth0@if2")],
		[interfaces.replace(ip, "203.0.113.1")],
		[twoNetworks.replace("10.1.2.3", ip), "--host", ip],
		[noLan],
		[""],
		[noLan.replace("docker0", "wg0")],
		...[
			"127.0.0.1",
			"0.0.0.0",
			"203.0.113.1",
			"172.32.0.5",
			"169.254.1.3",
			"10.0.0.999",
			"192.168.1.05",
			"192.168.1.20:3001",
			"10.0.0.1;exit",
		].map((host) => [
			`1: eth0 inet ${host}/24 scope global eth0`,
			"--host",
			host,
		]),
		[interfaces, "--host", "10.1.2.3"],
		[interfaces, "--host", "172.17.0.1"],
	])
		install(
			direct("--release", "0.7.0", ...args),
			({ docker, stderr }) => {
				assert.match(stderr, /--host/);
				assert.doesNotMatch(docker(), /pull|create|run |exec /);
			},
			{ expectedStatus: 1, env: { INTERFACES: addresses } },
		);
});

test("a busy HTTPS port can be freed and retried without leaving Docker resources", () => {
	for (const bind of ["0.0.0.0", ip, "[::]", "*"]) {
		install(
			(target, options) => {
				const busy = explicit(target, {
					...options,
					env: {
						...options.env,
						LISTENERS: `LISTEN 0 128 ${bind}:3000 0.0.0.0:*`,
					},
				});
				assert.equal(busy.status, 1);
				assert.match(busy.stderr, /3000/);
				assert.doesNotMatch(
					readFileSync(options.env.DOCKER_LOG, "utf8"),
					/pull|create|run | rm /,
				);
				return explicit(target, options);
			},
			({ stdout }) => assert.match(stdout, /Bittery is running/),
		);
	}
});

test("a failed container creation explains how to keep and reuse the reserved volume", () => {
	install(
		explicit,
		({ docker, stderr }) => {
			assert.match(docker(), /volume create/);
			assert.doesNotMatch(docker(), /volume rm|container rm|exec /);
			assert.match(stderr, /no container.*Update/);
			assert.ok(stderr.includes("ghcr.io/bittery-org/bittery:0.7.0"));
		},
		{ failsAt: "run --detach", expectedStatus: 1 },
	);
});

test("the installer refuses a remote daemon, existing resources and failed checks", () => {
	for (const env of [
		{ ENDPOINT: "ssh://server" },
		{ DOCKER_HOST: "tcp://server" },
		{ CONTAINERS: "bittery" },
		{ VOLUMES: "bittery" },
		{ DOCKER_FAILS_AT: "volume ls" },
		{ DOCKER_FAILS_AT: "container ls" },
		{ DOCKER_FAILS_AT: "pull" },
	])
		install(
			explicit,
			({ docker }) => assert.doesNotMatch(docker(), /create|run |exec | rm /),
			{ expectedStatus: 1, env },
		);
	for (const env of [{ DOCKER_FAILS_AT: "volume inspect" }, { RACED: "yes" }])
		install(
			explicit,
			({ docker }) => assert.doesNotMatch(docker(), /run |exec /),
			{ expectedStatus: 1, env },
		);
});

test("neither failed startup nor a wrong endpoint reveals the code, even on a terminal", () => {
	for (const env of [
		{ STATE: "exited unhealthy" },
		{ STATE: "running unhealthy" },
		{ DOCKER_FAILS_AT: "inspect --format {{.State" },
		{ DOCKER_FAILS_AT: "exec " },
		{ VERIFY: "90" },
		{ HTTP_STATUS: "302" },
		{ PAIRING: pairing.replace(ip, "127.0.0.1") },
		{ PAIRING: pairing.split("?")[0] },
	])
		install(
			inTerminal("--release", "0.7.0"),
			({ stdout, stderr, docker }) => {
				assert.doesNotMatch(
					stdout + stderr,
					/PRIVATE_QR|open#|pin=|Bittery is running/,
				);
				if (env.STATE) assert.doesNotMatch(docker(), /exec /);
			},
			{ expectedStatus: 1, env },
		);
});

test("bad options cannot silently switch modes, releases or inject settings", () => {
	for (const flags of [
		["--release", "0.6.0"],
		["--release", "latest"],
		["--release", "v"],
		["--release", "1.2.3/other"],
		["--release", "1.2.3", "--release", "2.0.0"],
		["--host"],
		["--check", "--domain", "here.test"],
		["--check", "--release", "0.7.1"],
		["--domain", ""],
		["--install-dir", "here"],
		["--database-url", "private"],
		["--domain", "here.test", "--host", ip],
		["--domain", "here.test", "--database-url", "private\nCOMPOSE_FILE=other"],
	])
		install(
			direct(...flags),
			({ target, docker, stdout, stderr }) => {
				assert.equal(existsSync(target), false);
				assert.doesNotMatch(docker(), /pull|create|run |exec /);
				assert.doesNotMatch(stdout + stderr, /private\nCOMPOSE_FILE|private$/m);
			},
			{ expectedStatus: 1 },
		);
});

test("a domain that was copied from the browser is taken as it is meant", () => {
	for (const typed of [
		"https://Bittery.example.com/",
		"http://bittery.example.com/sign-in?next=1",
		" bittery.example.com ",
	])
		install(installWith(typed), ({ read }) => {
			assert.match(read(".env"), /^DOMAIN=bittery\.example\.com$/m, typed);
		});
});

test("the installer refuses what is no domain and changes nothing", () => {
	for (const typed of [
		"https://",
		"bittery.example.com:8443",
		"my server",
		"127.0.0.1",
		"localhost",
		"local.localhost",
	])
		install(
			installWith(typed),
			({ target, stderr }) => {
				assert.match(stderr, /is no domain/, typed);
				assert.equal(existsSync(target), false);
			},
			{ expectedStatus: 1 },
		);
});

for (const name of [
	"COMPOSE_PROJECT_NAME",
	"DATABASE_URL",
	"BITTERY_STORAGE_ENDPOINT",
	"BITTERY_RELEASE",
	"JWT_SECRET",
	"BITTERY_STORAGE_SECRET_ACCESS_KEY",
	"TRUST_PROXY_MODE",
	"BITTERY_ALLOW_INSECURE_HTTP",
	"CORS_ORIGIN",
	"RATE_LIMIT_LOGIN_IP",
])
	test(`an exported ${name} cannot silently redirect later maintenance`, () => {
		install(
			withoutQuestions,
			({ target, docker, stderr }) => {
				assert.equal(existsSync(target), false);
				assert.doesNotMatch(docker(), /pull|create|run |stop|up -d/);
				assert.ok(stderr.includes(`unset ${name}`));
			},
			{ env: { [name]: "another" }, expectedStatus: 1 },
		);
	});

test("the helper refuses inherited release and credential settings before maintenance", () => {
	install(withoutQuestions, ({ withEnvironment, docker }) => {
		const before = docker();
		for (const name of [
			"BITTERY_RELEASE",
			"DOMAIN",
			"JWT_SECRET",
			"BITTERY_DOOR_KEY",
			"BITTERY_TLS_SPKI_SHA256",
			"BITTERY_STORAGE_SECRET_ACCESS_KEY",
			"BITTERY_STORAGE_ACCESS_KEY_ID",
			"SMTP_PASSWORD",
			"TRUST_PROXY_MODE",
			"BITTERY_ALLOW_INSECURE_HTTP",
			"CORS_ORIGIN",
			"RATE_LIMIT_LOGIN_IP",
		]) {
			const result = withEnvironment({ [name]: "synthetic-override" }, "check");
			assert.equal(result.status, 1, name);
			assert.ok(result.stderr.includes(`unset ${name}`));
			assert.doesNotMatch(result.stdout + result.stderr, /synthetic-override/);
		}
		assert.equal(docker(), before);
	});
});

test("the first Compose update warns about the rollback prerequisite before the command", () => {
	for (const file of [
		".github/workflows/release.yml",
		...["en", "de"].map(
			(lang) =>
				`apps/marketing/src/content/${lang}/docs/self-hosting/updating.md`,
		),
	]) {
		const text = read(file);
		const offset = text.indexOf("./bittery update");
		assert.ok(offset > 0, file);
		assert.match(text.slice(0, offset), /Python 3/, file);
	}
});

test("an empty exported profile cannot suppress the installer's database", () => {
	install(
		withoutQuestions,
		({ stderr }) => {
			assert.match(stderr, /unset COMPOSE_PROFILES/);
		},
		{ env: { COMPOSE_PROFILES: "" }, expectedStatus: 1 },
	);
});

test("only an explicit domain chooses Compose, also with piped input", () => {
	install(inTerminal("--domain", "bittery.example.com"), ({ read, stdout }) => {
		assert.match(read(".env"), /^COMPOSE_PROFILES=builtin-db$/m);
		assert.doesNotMatch(read(".env"), /^COMPOSE_PROJECT_NAME=/m);
		assert.doesNotMatch(stdout, /Choose/);
		assert.match(stdout, /https:\/\/bittery\.example\.com\/open#/);
	});
});

test("the password of an own database keeps its $", () => {
	const url = "postgresql://bittery:pa$word@db.example.com:5432/bittery";
	install(
		installWith("bittery.example.com", "--database-url", url),
		({ read }) => {
			assert.ok(read(".env").includes(`\nDATABASE_URL='${url}'\n`));
		},
	);
});

test("the installer rechecks project ownership after pulling images", () => {
	install(
		withoutQuestions,
		({ docker, stderr, target }) => {
			assert.match(stderr, /already has resources/);
			assert.doesNotMatch(docker(), / up -d| stop| exec /);
			assert.equal(existsSync(target), false);
		},
		{ env: { OCCUPIED_DURING_PULL: "yes" }, expectedStatus: 1 },
	);
});

test("a failed Compose pull can be retried through all installer checks", () => {
	install(
		(target, options) => {
			const failed = withoutQuestions(target, {
				...options,
				env: { ...options.env, DOCKER_FAILS_AT: " pull" },
			});
			assert.equal(failed.status, 1);
			assert.match(failed.stderr, /could not be loaded/);
			assert.doesNotMatch(failed.stderr, /docker compose up/);
			assert.equal(existsSync(target), false);
			return withoutQuestions(target, options);
		},
		({ docker }) =>
			assert.match(
				docker(),
				/compose --file docker-compose\.yml --env-file \.env up -d/,
			),
	);
});

test("database-only restores ignore inherited file destinations", () => {
	install(withoutQuestions, ({ target, docker, bittery, withEnvironment }) => {
		assert.equal(bittery("backup").status, 0);
		const before = docker().length;
		const result = withEnvironment(
			{ FILES_BESIDE: "unrelated-volume" },
			"restore",
			newestBackup(target),
			"--yes",
		);
		assert.equal(result.status, 0, result.stderr);
		assert.doesNotMatch(docker().slice(before), /unrelated-volume|\.restored/);
	});
});

test("a slow computer gets time for its first start, and no log grows without an end", () => {
	const compose = read("deploy/docker/docker-compose.yml");
	const services = compose
		.split(/^volumes:$/m)[0]
		.split(/^ {2}(?=\w+:$)/m)
		.slice(1);
	assert.equal(services.length, 5);
	for (const service of services) {
		assert.match(service, /^ {4}logging: \*log$/m);
		if (/^(postgres|server):/.test(service))
			assert.match(service, /^ {6}start_period: 5m$/m);
	}
});

test("Compose keeps the secret out of redirected output and ./bittery address shows it", () => {
	const seen = new Set();
	for (let run = 0; run < 2; run++)
		install(withoutQuestions, ({ target, read, stdout, bittery }) => {
			const key = /^BITTERY_DOOR_KEY=(.*)$/m.exec(read(".env"))?.[1] ?? "";
			assert.match(key, /^([2-9a-hjkmnp-z]{4}-){4}[2-9a-hjkmnp-z]{4}$/);
			seen.add(key);
			const address = `https://bittery.example.com/open#${key}`;
			assert.doesNotMatch(stdout, /open#/);
			assert.equal(bittery("address").stdout.trim(), address);
			assert.match(stdout, /Without the secret part: closed/);
			for (const name of FILES)
				assert.equal(statSync(join(target, name)).mode & 0o077, 0, name);
		});
	assert.equal(seen.size, 2);
});

test("after a failed Compose download the same command can start again", () => {
	for (const file of ["docker-compose.yml", "Caddyfile", "bittery"]) {
		install(
			(target, options) => {
				const failed = withoutQuestions(target, {
					...options,
					env: { ...options.env, FAILED_DOWNLOAD: file },
				});
				assert.equal(failed.status, 1);
				assert.equal(existsSync(target), false);
				return withoutQuestions(target, options);
			},
			({ read }) =>
				assert.equal(
					read(file),
					readFileSync(join(repositoryRoot, "deploy/docker", file), "utf8"),
				),
		);
	}
});

test("a fresh directory cannot adopt another Compose installation on the same host", () => {
	for (const env of [
		{ CONTAINERS: "bittery-postgres-1" },
		{ VOLUMES: "bittery_postgres_data" },
		{ NETWORKS: "bittery_default" },
		{ DOCKER_FAILS_AT: "volume ls" },
	])
		install(
			withoutQuestions,
			({ docker }) => {
				assert.deepEqual(changes(docker()), []);
			},
			{ expectedStatus: 1, env },
		);
});

test("Compose accepts a prepared empty directory or creates missing parents", () => {
	for (const prepared of [true, false]) {
		install(
			(target, options) => {
				if (prepared) mkdirSync(target);
				return withoutQuestions(
					prepared ? target : join(target, "new", "nested"),
					options,
				);
			},
			({ target }) => {
				const directory = prepared ? target : join(target, "new", "nested");
				assert.deepEqual(readdirSync(directory).sort(), [...FILES].sort());
				assert.equal(statSync(join(directory, ".env")).mode & 0o077, 0);
			},
		);
	}
});

test("Compose cannot overwrite files in a directory without .env", () => {
	install(
		(target, options) => {
			mkdirSync(target);
			writeFileSync(join(target, "Caddyfile"), "mine");
			return withoutQuestions(target, options);
		},
		({ read, docker }) => {
			assert.equal(read("Caddyfile"), "mine");
			assert.doesNotMatch(docker(), /pull|up -d/);
		},
		{ expectedStatus: 1 },
	);
});

test("a second run of the installer changes nothing", () => {
	install(withoutQuestions, ({ read, again, docker }) => {
		const before = FILES.map(read);
		const calls = docker();
		const { status, stderr } = again();
		assert.equal(status, 1);
		assert.deepEqual(FILES.map(read), before);
		// Only the look whether Docker is there.
		assert.match(
			docker().slice(calls.length),
			/^context inspect [^\n]+\ncompose version\n$/,
		);
		assert.match(stderr, /nothing was changed/);
		assert.match(stderr, /\.\/bittery update/);
		assert.match(stderr, /\.\/bittery address/);
	});
});

test("after an update that lets strangers in, nobody is told to start it again", () => {
	install(withoutQuestions, ({ bittery, docker, hear }) => {
		hear('{"allowPublicSignup":true}');
		const { status, stderr } = bittery("update", "0.7.0");
		assert.equal(status, 1);
		assert.equal(changes(docker()).at(-1), "compose stop");
		assert.doesNotMatch(stderr, /docker compose up/);
		assert.match(stderr, /\.\/bittery restore backups\//);
	});
});

test("a Server that answers a stranger is stopped", () => {
	install(
		withoutQuestions,
		({ docker, stdout }) => {
			assert.match(docker(), /^compose stop$/m);
			assert.doesNotMatch(stdout, /Bittery is running/);
		},
		{ knocked: '{"allowPublicSignup":true}', expectedStatus: 1 },
	);
});

const FILES = [".env", "Caddyfile", "docker-compose.yml", "bittery"];

/** The calls that change something, without the files they name. */
const changes = (log) =>
	log
		.split("\n")
		.filter((line) => line.startsWith("compose "))
		.map((line) =>
			line.replace(/--(project-directory|file|env-file) \S+ /g, ""),
		)
		.filter((line) => /^compose (pull|stop|up|restart)/.test(line));

test("an update loads everything, makes a backup and only then changes something", () => {
	install(withoutQuestions, ({ target, read, bittery, docker }) => {
		const before = read(".env");
		const own = `${read("Caddyfile")}\n# mine\n`;
		writeFileSync(join(target, "Caddyfile"), own);
		const installed = docker().length;
		const { status, stdout, stderr } = bittery("update", "0.7.0");
		assert.equal(status, 0, stderr);
		assert.equal(
			read(".env"),
			before.replace("BITTERY_RELEASE=0.6.0", "BITTERY_RELEASE=0.7.0"),
		);
		assert.equal(statSync(join(target, ".env")).mode & 0o077, 0);
		assert.equal(read("Caddyfile"), own);
		assert.match(stdout, /You have changed Caddyfile/);
		assert.deepEqual(changes(docker().slice(installed)), [
			"compose pull",
			"compose stop",
			"compose up -d --wait postgres",
			"compose up -d",
		]);
		const [backup] = readdirSync(join(target, "backups"));
		assert.match(backup, /^bittery-0\.6\.0-.*\.tar$/);
		assert.equal(statSync(join(target, "backups", backup)).mode & 0o077, 0);
		const held = spawnSync("tar", ["-xOf", backup, "bittery/.env"], {
			cwd: join(target, "backups"),
			encoding: "utf8",
		});
		assert.equal(held.stdout, before);
		assert.notEqual(bittery("update", "latest").status, 0);
		const older = bittery("update", "0.6.0");
		assert.equal(older.status, 1);
		assert.match(older.stderr, /\.\/bittery restore/);
	});
});

test("an update that fails before its end leaves everything as it was", () => {
	for (const [version, failsAt] of [
		["0.9.0", "nothing fails"],
		["0.8.0", "pull"],
		["0.8.0", "config --quiet"],
		["0.8.0", "pg_dump"],
	])
		install(withoutQuestions, ({ target, read, bittery, failAt }) => {
			const before = FILES.map(read);
			failAt(failsAt);
			const { status, stderr } = bittery("update", version);
			assert.equal(status, 1, failsAt);
			assert.match(stderr, /nothing has changed/i);
			assert.deepEqual(FILES.map(read), before);
			assert.deepEqual(readdirSync(target).sort(), [...FILES].sort());
		});
});

test("an update that does not work afterwards says how to go back", () => {
	install(withoutQuestions, ({ bittery, failAt }) => {
		failAt("8080");
		const { status, stdout, stderr } = bittery("update", "0.7.0");
		assert.equal(status, 1);
		assert.doesNotMatch(stdout, /is running/);
		assert.match(stderr, /The web app does not answer/);
		assert.match(stderr, /\.\/bittery restore backups\/bittery-0\.6\.0-/);
	});
});

test("an update starts Caddy again only when its file is another one", () => {
	install(withoutQuestions, ({ target, read, bittery, docker }) => {
		assert.equal(bittery("update", "0.7.0").status, 0);
		assert.doesNotMatch(docker(), /compose restart/);
		assert.equal(bittery("update", "0.8.0").status, 0);
		assert.match(read("Caddyfile"), /# new\n$/);
		assert.equal(changes(docker()).at(-1), "compose restart caddy");
		const left = readdirSync(target).sort();
		assert.deepEqual(left, [...FILES, "backups"].sort());
	});
});

test("a partial Compose start still checks access and never claims success", () => {
	for (const knocked of [CLOSED, '{"allowPublicSignup":true}']) {
		install(
			withoutQuestions,
			({ docker, stdout }) => {
				assert.match(docker(), /compose exec -T server/);
				if (knocked !== CLOSED) assert.match(docker(), /^compose stop$/m);
				assert.doesNotMatch(stdout, /Bittery is running/);
			},
			{ failsAt: " up -d", knocked, expectedStatus: 1 },
		);
	}
});

test("the installer calls it a success only when everything answers", () => {
	for (const [failsAt, problem] of [
		["healthz", /The server does not answer/],
		["registration-status", /The database does not answer/],
		["8080", /The web app does not answer/],
	])
		install(
			withoutQuestions,
			({ stdout, stderr }) => {
				assert.doesNotMatch(stdout, /Bittery is running/);
				assert.match(stderr, problem);
				assert.match(stderr, /\.\/bittery address/);
			},
			{ failsAt, expectedStatus: 1 },
		);
	install(
		withoutQuestions,
		({ stdout, stderr }) => {
			assert.doesNotMatch(stdout, /Bittery is running/);
			assert.match(stderr, /Caddy does not answer/);
		},
		{ knocked: "", expectedStatus: 1 },
	);
});

test("the installer prints the logical directory for a symlink with a trailing slash", () => {
	install(
		(target, options) => {
			mkdirSync(`${target}-data`);
			symlinkSync(`${target}-data`, target);
			return withoutQuestions(`${target}/`, options);
		},
		({ stdout, target }) =>
			assert.ok(stdout.includes(`Install dir: ${target}\n`)),
	);
});

test("the installer knows its address also for a folder that is named from here", () => {
	const intoAFolder = (_, options) => {
		const script = resolve(repositoryRoot, "deploy/install.sh");
		const flags = [
			"--domain",
			"bittery.example.com",
			"--install-dir",
			"bittery",
		];
		const rest = { input: "", detached: true };
		return spawnSync("bash", [script, ...flags], { ...options, ...rest });
	};
	install(intoAFolder, ({ stdout, read, target }) => {
		assert.doesNotMatch(stdout, /open#/);
		assert.ok(stdout.includes(`Install dir: ${realpathSync(target)}`));
		// Nobody named a release, so it is the newest one.
		assert.match(read(".env"), /^BITTERY_RELEASE=0\.6\.0$/m);
	});
});

test("a restore refuses what is no complete backup and changes nothing", () => {
	install(withoutQuestions, ({ target, read, bittery, docker }) => {
		const before = FILES.map(read);
		const calls = docker();
		writeFileSync(join(target, "no.tar"), "nothing");
		for (const file of ["no.tar", "missing.tar"]) {
			const { status } = bittery("restore", file, "--yes");
			assert.equal(status, 1);
		}
		assert.deepEqual(FILES.map(read), before);
		assert.equal(docker(), calls);
	});
});

/** Docker Compose takes such a file under each of these names. */
const OVERRIDES = [
	...["docker-compose.override.yml", "docker-compose.override.yaml"],
	...["compose.override.yml", "compose.override.yaml"],
];
const newestBackup = (target) =>
	`backups/${readdirSync(join(target, "backups")).sort().at(-1)}`;

test("a Compose backup uses the destination directory's database volume on restore", () => {
	install(withoutQuestions, ({ target, bittery }) => {
		assert.equal(bittery("backup").status, 0);
		const destination = join(target, "destination");
		mkdirSync(destination);
		const archive = join(target, newestBackup(target));
		assert.equal(
			spawnSync("tar", ["-xf", archive, "-C", destination]).status,
			0,
		);
		const files = join(destination, "bittery");
		// Resolve exactly the files the restore prepares, without starting or stopping anything.
		const config = spawnSync(
			"docker",
			[
				"compose",
				"--project-directory",
				destination,
				"--env-file",
				join(files, ".env"),
				"--file",
				join(files, "docker-compose.yml"),
				"config",
				"--format",
				"json",
			],
			{
				cwd: destination,
				encoding: "utf8",
				env: { PATH: process.env.PATH, HOME: process.env.HOME },
			},
		);
		assert.equal(config.status, 0, config.stderr);
		assert.equal(
			JSON.parse(config.stdout).volumes.postgres_data.name,
			"destination_postgres_data",
		);
	});
});

test("valid Compose names still work when the configuration quotes them", () => {
	for (const name of ["2026", "off"]) {
		install(
			(target, options) => withoutQuestions(join(target, name), options),
			({ docker }) => {
				assert.ok(
					docker().includes(`label=com.docker.compose.project=${name}\n`),
				);
			},
			{ env: { CONFIG_PATH: process.env.PATH } },
		);
	}
});

test("a fresh restore refuses a project that resolves to an occupied name", () => {
	install(withoutQuestions, ({ target, bittery, docker, restoreAt }) => {
		assert.equal(bittery("backup").status, 0);
		const archive = join(target, newestBackup(target));
		for (const folder of ["Bit.tery", "B.ittery"]) {
			const before = docker().length;
			const result = restoreAt(join(target, folder), archive, {
				VOLUMES: "bittery_postgres_data",
			});
			assert.equal(result.status, 1, result.stderr);
			assert.match(result.stderr, /project bittery /);
			assert.match(result.stderr, /bittery_postgres_data/);
			assert.doesNotMatch(
				docker().slice(before),
				/ pull| stop| run | up | exec /,
			);
		}
	});
});

test("a restore refuses a database URL inherited from the operator's shell", () => {
	install(withoutQuestions, ({ target, bittery, docker, restoreAt }) => {
		assert.equal(bittery("backup").status, 0);
		const archive = join(target, newestBackup(target));
		const before = docker().length;
		const result = restoreAt(join(target, "other"), archive, {
			DATABASE_URL: "postgresql://wrong.example/unrelated",
		});
		assert.equal(result.status, 1);
		assert.match(result.stderr, /unset DATABASE_URL/);
		assert.doesNotMatch(
			result.stderr + result.stdout + docker().slice(before),
			/wrong\.example| pull| stop| run | up | exec /,
		);
	});
});

const separateDatabaseNetwork =
	"services: { server: { networks: [private] }, postgres: { networks: [private] } }\nnetworks: { private: {} }";

test("an archived override must not redirect a fresh restore to other storage", () => {
	for (const override of [
		separateDatabaseNetwork,
		"services: { server: { networks: [default, private] } }\nnetworks: { private: {} }",
		"volumes: { postgres_data: { name: other_postgres_data, external: true } }",
		"services: { postgres: { volumes: [./other:/var/lib/postgresql] } }",
		"services: { server: { environment: { DATABASE_URL: 'postgresql://wrong.example/unrelated' } } }",
	]) {
		install(withoutQuestions, ({ target, bittery, docker, restoreAt }) => {
			writeFileSync(join(target, OVERRIDES[0]), `${override}\n`);
			assert.equal(bittery("backup").status, 0);
			const before = docker().length;
			const result = restoreAt(
				join(target, "other"),
				join(target, newestBackup(target)),
				{},
			);
			assert.equal(result.status, 1);
			assert.match(result.stderr, /restore destination/i);
			assert.doesNotMatch(
				result.stderr + result.stdout + docker().slice(before),
				/wrong\.example| pull| stop| run | up | exec /,
			);
		});
	}
});

test("an existing installation refuses an exported project before restoring", () => {
	install(withoutQuestions, ({ target, bittery, withEnvironment, docker }) => {
		assert.equal(bittery("backup").status, 0);
		const before = docker();
		const result = withEnvironment(
			{ COMPOSE_PROJECT_NAME: "another" },
			"restore",
			newestBackup(target),
			"--yes",
		);
		assert.equal(result.status, 1);
		assert.match(result.stderr, /unset COMPOSE_PROJECT_NAME/);
		assert.equal(docker(), before);
	});
});

test("backup and restore keep the Compose project through directory symlinks", () => {
	install(withoutQuestions, ({ target, docker, withEnvironment }) => {
		const data = `${target}-data`;
		renameSync(target, data);
		symlinkSync(data, target);
		// The containers were started through a symlink to the parent folder.
		const home = `${target}-home`;
		symlinkSync(".", home);
		const env = {
			CONFIG_PATH: process.env.PATH,
			CONTAINERS: `dir=${join(home, "bittery")}`,
		};
		const backup = withEnvironment(env, "backup");
		assert.equal(backup.status, 0, backup.stderr);
		assert.match(docker(), /--network bittery_default /);
		const restore = withEnvironment(
			env,
			"restore",
			newestBackup(target),
			"--yes",
		);
		assert.equal(restore.status, 0, restore.stderr);
		assert.doesNotMatch(docker(), /--network bittery-data_default /);
	});
});

test("a copied configuration cannot restore over another live Compose project", () => {
	install(withoutQuestions, ({ target, bittery, withEnvironment, docker }) => {
		assert.equal(bittery("backup").status, 0);
		const before = docker().length;
		const result = withEnvironment(
			{ CONTAINERS: "dir=/another/installation" },
			"restore",
			newestBackup(target),
			"--yes",
		);
		assert.equal(result.status, 1);
		assert.match(result.stderr, /another directory/);
		assert.doesNotMatch(
			docker().slice(before),
			/ pull| stop| run | up | exec /,
		);
	});
});

test("after Compose down, retained volumes require confirmation before restore", () => {
	install(
		withoutQuestions,
		({ target, bittery, withEnvironment, confirmRestore, docker }) => {
			assert.equal(bittery("backup").status, 0);
			const archive = newestBackup(target);
			const env = {
				CONFIG_PATH: process.env.PATH,
				VOLUMES: "unrelated\nbittery_postgres_data",
			};
			const before = docker().length;
			const unattended = withEnvironment(env, "restore", archive, "--yes");
			assert.equal(unattended.status, 1);
			assert.match(unattended.stderr, /bittery_postgres_data/);
			assert.doesNotMatch(unattended.stderr, /unrelated/);
			assert.equal(confirmRestore(archive, env, "yes\nother\n").status, 1);
			assert.doesNotMatch(
				docker().slice(before),
				/ pull| stop| run | up | exec /,
			);
			const confirmed = confirmRestore(
				archive,
				env,
				"yes\nbittery_postgres_data\n",
			);
			assert.equal(confirmed.status, 0, confirmed.stderr);
		},
	);
});

test("the project can restore a backup from before built-in storage was enabled", () => {
	install(withoutQuestions, ({ target, read, bittery, withEnvironment }) => {
		const original = read(".env");
		assert.equal(bittery("backup").status, 0);
		const storage = original
			.replace(
				"COMPOSE_PROFILES=builtin-db",
				"COMPOSE_PROFILES=builtin-db,storage",
			)
			.replace(/^# BITTERY_STORAGE_/gm, "BITTERY_STORAGE_");
		assert.match(storage, /^BITTERY_STORAGE_BUCKET=bittery-storage$/m);
		writeFileSync(join(target, ".env"), storage);
		const result = withEnvironment(
			{ CONFIG_PATH: process.env.PATH },
			"restore",
			newestBackup(target),
			"--yes",
		);
		assert.equal(result.status, 0, result.stderr);
		assert.equal(read(".env"), original);
	});
});

test("an update checks that rollback is available before stopping services", () => {
	install(withoutQuestions, ({ target, bittery, docker }) => {
		const before = docker();
		writeFileSync(join(target, "..", "python3"), "#!/bin/sh\nexit 1\n", {
			mode: 0o755,
		});
		const result = bittery("update", "0.7.0");
		assert.equal(result.status, 1);
		assert.match(result.stderr, /Python 3/);
		assert.equal(docker(), before);
	});
});

for (const [part, override, installed] of [
	["network", separateDatabaseNetwork],
	[
		"network name",
		separateDatabaseNetwork.replace(
			"private: {}",
			"private: { name: original }",
		),
		separateDatabaseNetwork.replace(
			"private: {}",
			"private: { name: replacement }",
		),
	],
	[
		"volume",
		"volumes: { postgres_data: { name: original_db, external: true } }",
	],
]) {
	test(`an archive cannot replace the database ${part} of an existing installation`, () => {
		install(
			withoutQuestions,
			({ target, bittery, withEnvironment, docker }) => {
				const file = join(target, OVERRIDES[0]);
				writeFileSync(file, `${override}\n`);
				assert.equal(bittery("backup").status, 0);
				if (installed) writeFileSync(file, `${installed}\n`);
				else rmSync(file);
				const before = docker().length;
				const result = withEnvironment(
					{ CONFIG_PATH: process.env.PATH },
					"restore",
					newestBackup(target),
					"--yes",
				);
				assert.equal(result.status, 1);
				assert.match(result.stderr, /restore destination/i);
				assert.doesNotMatch(
					docker().slice(before),
					/ pull| stop| run | up | exec /,
				);
			},
		);
	});
}

for (const [mount, override, destination] of [
	[
		"bind mount",
		"services: { postgres: { volumes: [./pgdata:/var/lib/postgresql] } }",
		/pgdata/,
	],
	[
		"named volume with driver options",
		"volumes: { postgres_data: { driver: local, driver_opts: { type: none, o: bind, device: ./pgdata } } }",
		/bittery_postgres_data/,
	],
]) {
	test(`after Compose down, a database on a ${mount} requires confirmation`, () => {
		install(
			withoutQuestions,
			({ target, bittery, withEnvironment, docker }) => {
				writeFileSync(join(target, OVERRIDES[0]), `${override}\n`);
				mkdirSync(join(target, "pgdata"));
				writeFileSync(join(target, "pgdata", "example"), "local");
				assert.equal(bittery("backup").status, 0);
				const before = docker().length;
				const result = withEnvironment(
					{ CONFIG_PATH: process.env.PATH },
					"restore",
					newestBackup(target),
					"--yes",
				);
				assert.equal(result.status, 1);
				assert.match(result.stderr, destination);
				assert.doesNotMatch(
					docker().slice(before),
					/ pull| stop| run | up | exec /,
				);
			},
		);
	});
}

test("a prepared replacement can restore to its own custom database folder", () => {
	install(withoutQuestions, ({ target, read, bittery, restoreAt }) => {
		writeFileSync(
			join(target, OVERRIDES[0]),
			"services: { postgres: { volumes: [./pgdata:/var/lib/postgresql] } }\n",
		);
		assert.equal(bittery("backup").status, 0);
		const replacement = join(target, "replacement");
		mkdirSync(replacement);
		for (const name of [
			".env",
			"docker-compose.yml",
			"Caddyfile",
			OVERRIDES[0],
		]) {
			writeFileSync(join(replacement, name), read(name));
		}
		const result = restoreAt(
			replacement,
			join(target, newestBackup(target)),
			{},
		);
		assert.equal(result.status, 0, result.stderr);
	});
});

test("a fresh restore refuses a fixed volume in the main Compose file", () => {
	install(withoutQuestions, ({ target, read, bittery, restoreAt, docker }) => {
		writeFileSync(
			join(target, "docker-compose.yml"),
			read("docker-compose.yml").replace(
				"  postgres_data:\n",
				"  postgres_data:\n    name: original_db\n",
			),
		);
		assert.equal(bittery("backup").status, 0);
		const before = docker().length;
		const result = restoreAt(
			join(target, "other"),
			join(target, newestBackup(target)),
			{},
		);
		assert.equal(result.status, 1);
		assert.match(result.stderr, /restore destination/i);
		assert.doesNotMatch(
			docker().slice(before),
			/ pull| stop| run | up | exec /,
		);
	});
});

test("a failed fresh restore explains what to do if Docker stopped answering", () => {
	install(withoutQuestions, ({ target, bittery, restoreAt }) => {
		assert.equal(bittery("backup").status, 0);
		const result = restoreAt(
			join(target, "other"),
			join(target, newestBackup(target)),
			{ DOCKER_FAILS_AT: "printenv server DATABASE_URL", PARTIAL: "offline" },
		);
		assert.equal(result.status, 1);
		assert.doesNotMatch(result.stderr, /nothing has changed/i);
		assert.match(result.stderr, /unused project/i);
	});
});

test("a fresh restore accepts another service without storage and keeps HTTPS on port 443", () => {
	install(withoutQuestions, ({ target, bittery, restoreAt }) => {
		writeFileSync(
			join(target, OVERRIDES[0]),
			'services:\n  extra: { image: alpine }\n  caddy:\n    ports: !override ["127.0.0.1:80:80", "127.0.0.1:443:443"]\n',
		);
		assert.equal(bittery("backup").status, 0);
		const result = restoreAt(
			join(target, "other"),
			join(target, newestBackup(target)),
			{},
		);
		assert.equal(result.status, 0, result.stderr);
	});
});

for (const partial of ["volume", "container"]) {
	test(`a fresh restore can retry with a leftover ${partial} from the failed attempt`, () => {
		install(withoutQuestions, ({ target, bittery, docker, restoreAt }) => {
			assert.equal(bittery("backup").status, 0);
			const archive = join(target, newestBackup(target));
			const here = join(realpathSync(target), "fresh");
			const fail = restoreAt(here, archive, {
				DOCKER_FAILS_AT:
					partial === "volume"
						? "up -d --wait postgres"
						: "printenv server DATABASE_URL",
				PARTIAL: partial,
				CREATED: "yesterday",
			});
			assert.equal(fail.status, 1);
			assert.match(docker(), /up -d --wait postgres/);
			assert.equal(existsSync(join(here, ".env")), false);
			const resources = {
				VOLUMES: "fresh_postgres_data",
				NETWORKS: "fresh_default",
				CREATED: "yesterday",
				CONTAINERS: partial === "container" ? "postgres" : "",
			};
			for (const other of [
				...(partial === "container"
					? [{ OWNER: "/another/installation" }]
					: []),
				{ CONTAINERS: "someone-else" },
				{ CREATED: "today" },
				{ NETWORKS: "another" },
			]) {
				const before = docker().length;
				assert.equal(
					restoreAt(here, archive, { ...resources, ...other }).status,
					1,
				);
				assert.doesNotMatch(
					docker().slice(before),
					/ pull| stop| run | up | exec /,
				);
			}
			const retried = restoreAt(here, archive, resources);
			assert.equal(retried.status, 0, retried.stderr);
			assert.equal(existsSync(join(here, ".bittery-restore")), false);
		});
	});
}

test("a restore stops before anything if a file here would change what comes back", () => {
	for (const name of OVERRIDES)
		install(withoutQuestions, ({ target, read, bittery, docker }) => {
			assert.equal(bittery("backup").status, 0);
			const later = "services: { web: { image: another } }\n";
			writeFileSync(join(target, name), later);
			const calls = docker();
			const { status, stderr } = bittery(
				...["restore", newestBackup(target), "--yes"],
			);
			assert.equal(status, 1);
			assert.match(stderr, new RegExp(`${name} .*not in the backup`));
			assert.match(stderr, /nothing has changed/);
			assert.equal(docker(), calls);
			assert.equal(read(name), later);
		});
});

test("a restore brings back the changes from the backup, says so, and prepares with them", () => {
	for (const name of OVERRIDES)
		install(withoutQuestions, ({ target, read, bittery, docker }) => {
			const inTheBackup = "services: { web: { image: one } }\n";
			writeFileSync(join(target, name), inTheBackup);
			assert.equal(bittery("backup").status, 0);
			writeFileSync(join(target, name), "services: {}\n");
			const before = docker().length;
			const { status, stdout, stderr } = bittery(
				...["restore", newestBackup(target), "--yes"],
			);
			assert.equal(status, 0, stderr);
			assert.match(stdout, new RegExp(`Your ${name} is replaced`));
			assert.equal(read(name), inTheBackup);
			const prepared = docker()
				.slice(before)
				.split("\n")
				.filter((line) => line.includes("--project-directory"));
			assert.ok(prepared.length > 3);
			for (const line of prepared)
				assert.match(line, new RegExp(`--file \\S+parts/${name} `));
		});
});

test("an update prepares with the changes that stay", () => {
	for (const name of OVERRIDES)
		install(withoutQuestions, ({ target, bittery, docker }) => {
			writeFileSync(join(target, name), "services: {}\n");
			assert.equal(bittery("update", "0.7.0").status, 0);
			assert.match(
				docker(),
				new RegExp(`--project-directory .* --file \\S*${name} pull$`, "m"),
			);
		});
});

test("Compose and Caddy give the Server its secret and write it into no log", () => {
	assert.match(
		read("deploy/docker/docker-compose.yml"),
		/BITTERY_DOOR_KEY=\$\{BITTERY_DOOR_KEY:\?/,
	);
	for (const place of ["docker", "railway"]) {
		const [, log] =
			/^\tlog default \{\n([\s\S]*?)^\t\}/m.exec(
				read(`deploy/${place}/Caddyfile`),
			) ?? [];
		assert.match(log ?? "", /request>headers>Bittery-Door delete/, place);
		assert.match(log ?? "", /request>uri query \{\s+replace k REDACTED/, place);
	}
	assert.match(read("deploy/docker/Caddyfile"), /header_up -Cookie/);
});

test("the template for Railway names only what it brings, and only Caddy is public", () => {
	const { services, buckets } = JSON.parse(
		read("deploy/railway/template.json"),
	);
	const service = (name) => services.find((it) => it.name === name);
	assert.deepEqual(
		services.filter((it) => it.public).map(({ name }) => name),
		["Caddy"],
	);
	const releases = ["Server", "Web"].map(
		(name) => service(name).image.split(":")[1],
	);
	assert.deepEqual(releases, ["X.Y.Z", "X.Y.Z"]);
	for (const { name, variables } of services)
		for (const [variable, { value, description }] of Object.entries(
			variables,
		)) {
			assert.ok(description, `${name} says what ${variable} is for`);
			for (const [, from, key] of value.matchAll(
				/\$\{\{(?:(\w+)\.)?(\w+)\}\}/g,
			)) {
				if (buckets.includes(from)) continue;
				const source = service(from ?? name);
				assert.ok(source, `${variable} of ${name} asks ${from}`);
				const isThere =
					key in source.variables ||
					key === "RAILWAY_PRIVATE_DOMAIN" ||
					(key === "RAILWAY_PUBLIC_DOMAIN" && source.public) ||
					(source.database && key === "DATABASE_URL");
				assert.ok(isThere, `${variable} of ${name} asks for ${key}`);
			}
		}
	const caddy = service("Caddy");
	const asked = read("deploy/railway/Caddyfile").matchAll(/\{\$(\w+)/g);
	for (const [, name] of asked)
		assert.ok(
			name in caddy.variables || caddy.start.includes(`export ${name}=`),
			`Caddy has ${name}`,
		);
});

test("on Railway the Server gets the address of the visitor from the header Railway sets", () => {
	const caddyfile = read("deploy/railway/Caddyfile");
	const toServer = caddyfile.match(
		/reverse_proxy \{\$SERVER\} \{[\s\S]*?\n\t\t\}/g,
	);
	assert.equal(toServer.length, 2);
	for (const block of toServer)
		assert.match(block, /header_up X-Forwarded-For \{header\.X-Real-IP\}/);
});

test("the container checks HTTPS only for a configured origin", () => {
	const dockerfile = read("deploy/container/Dockerfile");
	const [, command] = dockerfile.match(/HEALTHCHECK[^\n]*\n\s*CMD (\[.*\])/);
	const [shell, flag, probe] = JSON.parse(command);
	for (const [setting, scheme] of [
		["", "http"],
		[" \t ", "http"],
		[" https://home.test ", "https"],
	]) {
		const result = spawnSync(shell, [flag, `wget() { echo "$@"; }\n${probe}`], {
			env: { BITTERY_HTTPS_URL: setting, PORT: "3131" },
			encoding: "utf8",
		});
		assert.equal(result.status, 0, result.stderr);
		assert.ok(
			result.stdout.trim().endsWith(`${scheme}://127.0.0.1:3131/healthz`),
			result.stdout,
		);
	}
});
