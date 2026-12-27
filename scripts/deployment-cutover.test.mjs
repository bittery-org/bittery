import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
	chmodSync,
	existsSync,
	mkdtempSync,
	readdirSync,
	readFileSync,
	realpathSync,
	rmSync,
	statSync,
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

// Docker, the downloads and the look at open ports are stand-ins. The person types into a terminal of their own.
const IN_A_TERMINAL = `
import os, pty, sys
pid, terminal = pty.fork()
if pid == 0:
    os.execvp("bash", ["bash", "-c", 'cat "$1" | bash', "bash", sys.argv[1]])
os.write(terminal, sys.argv[2].encode())
try:
    while os.read(terminal, 4096): pass
except OSError: pass
sys.exit(os.waitstatus_to_exitcode(os.waitpid(pid, 0)[1]))
`;
const DOCKER = `#!/bin/sh
echo "$@" >> "$DOCKER_LOG"
case "$*" in
  *"$DOCKER_FAILS_AT"*) exit 1 ;;
  *registration-status*) echo '{"allowPublicSignup":true}' ;;
  *"config --services") printf 'caddy\\nserver\\nweb\\npostgres\\n' ;;
  *config) echo "name: bittery" ;;
  *printenv*) echo "postgresql://bittery@postgres/bittery" ;;
  *pg_dump*) echo "-- PostgreSQL database dump complete" ;;
esac
exit 0
`;
const FINDS_NOTHING = "#!/bin/sh\nexit 1\n";
/** Downloads come from this checkout. A knock hears what the test says. */
const CURL = `#!/bin/sh
for each in "$@"; do case "$each" in
  *registration-status) echo "$KNOCKED"; exit 0;;
  */releases/latest) echo "https://github.com/bittery-org/bittery/releases/tag/v0.6.0"; exit 0;;
  *"/v$NEVER_RELEASED/"*) exit 22;;
esac; done
while [ "$1" != -o ]; do from="$1"; shift; done
cat "${repositoryRoot}/deploy/docker/$(basename "$from")" > "$2"
case "$from" in *"/v$CHANGED_IN/"*/Caddyfile) echo "# new" >> "$2";; esac
`;
const CLOSED = '{"code":"SERVER_CLOSED"}';

/** Runs the installer in a directory of its own and hands it to `look` while everything is still there. */
function install(
	run,
	look,
	{ knocked = CLOSED, failsAt = "nothing fails", expectedStatus = 0 } = {},
) {
	const directory = mkdtempSync(join(tmpdir(), "bittery-install-"));
	try {
		for (const [name, text] of [
			["docker", DOCKER],
			["curl", CURL],
			["ss", FINDS_NOTHING],
			["lsof", FINDS_NOTHING],
			// Nobody waits in a test.
			["sleep", "#!/bin/sh\n"],
		]) {
			writeFileSync(join(directory, name), text);
			chmodSync(join(directory, name), 0o755);
		}
		const target = join(directory, "bittery");
		const options = {
			env: {
				...process.env,
				PATH: `${directory}:${process.env.PATH}`,
				KNOCKED: knocked,
				DOCKER_LOG: join(directory, "docker.log"),
				// The release whose Caddyfile is another one.
				CHANGED_IN: "0.8.0",
				NEVER_RELEASED: "0.9.0",
				DOCKER_FAILS_AT: failsAt,
			},
			cwd: directory,
			// It starts hundreds of small programs, and that takes long on a busy computer.
			timeout: 60_000,
			encoding: "utf8",
		};
		const { status, stdout, stderr } = run(target, options);
		assert.equal(status, expectedStatus, stderr);
		look({
			target,
			stdout,
			read: (name) => readFileSync(join(target, name), "utf8"),
			stderr,
			bittery: (...args) => spawnSync(join(target, "bittery"), args, options),
			/** Docker fails at every call with these words from now on. */
			failAt: (words) => {
				options.env.DOCKER_FAILS_AT = words;
			},
			/** A knock hears this from now on. */
			hear: (answer) => {
				options.env.KNOCKED = answer;
			},
			again: () => run(target, options),
			docker: () => readFileSync(options.env.DOCKER_LOG, "utf8"),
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

test("the documented one-line command asks its questions in the terminal", () => {
	const script = resolve(repositoryRoot, "deploy/install.sh");
	install(
		(target, options) => {
			const answers = `bittery.example.com\n\n${target}\n`;
			const program = ["-c", IN_A_TERMINAL, script, answers];
			return spawnSync("python3", program, options);
		},
		({ read }) => {
			assert.match(read(".env"), /^DOMAIN=bittery\.example\.com$/m);
			assert.match(read(".env"), /^BITTERY_RELEASE=0\.6\.0$/m);
		},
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
	for (const typed of ["https://", "bittery.example.com:8443", "my server"])
		install(
			installWith(typed),
			({ target, stderr }) => {
				assert.match(stderr, /is no domain/, typed);
				assert.equal(existsSync(target), false);
			},
			{ expectedStatus: 1 },
		);
});

test("the installer asks nothing when the domain is named", () => {
	const script = resolve(repositoryRoot, "deploy/install.sh");
	install(
		(target, options) => {
			const flags = `--domain bittery.example.com --install-dir ${target}`;
			const command = `bash ${script} ${flags}`;
			// Whoever asks here waits for an answer that never comes.
			const program = ["-c", IN_A_TERMINAL.replace('cat "$1" | bash', command)];
			return spawnSync("python3", [...program, script, ""], options);
		},
		({ read, stdout }) => {
			assert.match(read(".env"), /^COMPOSE_PROFILES=builtin-db$/m);
			assert.doesNotMatch(stdout, /Choose/);
		},
	);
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

test("images that cannot be loaded do not leave somebody without a next step", () => {
	install(
		withoutQuestions,
		({ target, stderr }) => {
			assert.match(stderr, /could not be loaded/);
			assert.ok(stderr.includes(`cd ${target}`));
			assert.match(stderr, /docker compose up -d && \.\/bittery check/);
		},
		{ failsAt: "compose pull", expectedStatus: 1 },
	);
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

test("the installer makes the secret part of the address and shows the whole one", () => {
	const seen = new Set();
	for (let run = 0; run < 2; run++)
		install(withoutQuestions, ({ target, read, stdout, bittery }) => {
			const key = /^BITTERY_DOOR_KEY=(.*)$/m.exec(read(".env"))?.[1] ?? "";
			assert.match(key, /^([2-9a-hjkmnp-z]{4}-){4}[2-9a-hjkmnp-z]{4}$/);
			seen.add(key);
			const address = `https://bittery.example.com/open#${key}`;
			assert.ok(stdout.includes(address));
			assert.equal(bittery("address").stdout.trim(), address);
			assert.match(stdout, /Without the secret part: closed/);
			for (const name of FILES)
				assert.equal(statSync(join(target, name)).mode & 0o077, 0, name);
		});
	assert.equal(seen.size, 2);
});

test("a second run of the installer changes nothing", () => {
	install(withoutQuestions, ({ read, again, docker }) => {
		const before = FILES.map(read);
		const calls = docker();
		const { status, stderr } = again();
		assert.equal(status, 1);
		assert.deepEqual(FILES.map(read), before);
		// Only the look whether Docker is there.
		assert.equal(docker(), `${calls}compose version\n`);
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
		const key = /^BITTERY_DOOR_KEY=(.*)$/m.exec(read(".env"))?.[1];
		assert.ok(stdout.includes(`https://bittery.example.com/open#${key}`));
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
