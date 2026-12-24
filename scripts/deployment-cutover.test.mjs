import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
	chmodSync,
	mkdtempSync,
	readdirSync,
	readFileSync,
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

test("the Server image builds with the Rust version of rust-toolchain.toml", () => {
	const version = read("rust-toolchain.toml").match(/channel = "([^"]+)"/)?.[1];
	assert.match(
		read("apps/server/Dockerfile"),
		new RegExp(`^FROM rust:${version}-`, "m"),
	);
});

test("installer persists the exact coordinated release", () => {
	const installer = read("deploy/install.sh");
	assert.match(installer, /--release/);
	assert.match(installer, /BITTERY_RELEASE=\$\{BITTERY_RELEASE\}/);
	assert.match(installer, /\/v\$\{BITTERY_RELEASE\}/);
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
[ "$2" = ps ] && echo "(healthy)"
exit 0
`;
const FINDS_NOTHING = "#!/bin/sh\nexit 1\n";
/** Downloads come from this checkout. A knock hears what the test says. */
const CURL = `#!/bin/sh
for each in "$@"; do case "$each" in *registration-status) echo "$KNOCKED"; exit 0;; esac; done
while [ "$1" != -o ]; do from="$1"; shift; done
cat "${repositoryRoot}/deploy/docker/$(basename "$from")" > "$2"
case "$from" in *"/v$CHANGED_IN/"*/Caddyfile) echo "# new" >> "$2";; esac
`;
const CLOSED = '{"code":"SERVER_CLOSED"}';

/** Runs the installer in a directory of its own and hands it to `look` while everything is still there. */
function install(run, look, { knocked = CLOSED, expectedStatus = 0 } = {}) {
	const directory = mkdtempSync(join(tmpdir(), "bittery-install-"));
	try {
		for (const [name, text] of [
			["docker", DOCKER],
			["curl", CURL],
			["ss", FINDS_NOTHING],
			["lsof", FINDS_NOTHING],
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
			},
			timeout: 20_000,
			encoding: "utf8",
		};
		const { status, stdout, stderr } = run(target, options);
		assert.equal(status, expectedStatus, stderr);
		look({
			target,
			stdout,
			read: (name) => readFileSync(join(target, name), "utf8"),
			bittery: (...args) => spawnSync(join(target, "bittery"), args, options),
			again: () => run(target, options),
			docker: () => readFileSync(options.env.DOCKER_LOG, "utf8"),
		});
	} finally {
		rmSync(directory, { recursive: true, force: true });
	}
}

const withoutQuestions = (target, options) =>
	spawnSync(
		"bash",
		[
			resolve(repositoryRoot, "deploy/install.sh"),
			...["--domain", "bittery.example.com"],
			...["--release", "0.6.0", "--install-dir", target],
		],
		{ ...options, input: "", detached: true },
	);

test("the documented one-line command asks its questions in the terminal", () => {
	const script = resolve(repositoryRoot, "deploy/install.sh");
	install(
		(target, options) => {
			const answers = `bittery.example.com\n0.6.0\n\n${target}\n`;
			const program = ["-c", IN_A_TERMINAL, script, answers];
			return spawnSync("python3", program, options);
		},
		({ read }) => {
			assert.match(read(".env"), /^DOMAIN=bittery\.example\.com$/m);
			assert.match(read(".env"), /^BITTERY_RELEASE=0\.6\.0$/m);
		},
	);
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
			for (const name of [".env", "Caddyfile", "docker-compose.yml", "bittery"])
				assert.equal(statSync(join(target, name)).mode & 0o077, 0, name);
		});
	assert.equal(seen.size, 2);
});

test("a second run of the installer changes nothing", () => {
	install(withoutQuestions, ({ read, again, docker }) => {
		const files = [".env", "Caddyfile", "docker-compose.yml", "bittery"];
		const before = files.map(read);
		const calls = docker();
		const { status, stderr } = again();
		assert.equal(status, 1);
		assert.deepEqual(files.map(read), before);
		// Only the look whether Docker is there.
		assert.equal(docker(), `${calls}compose version\n`);
		assert.match(stderr, /nothing was changed/);
		assert.match(stderr, /\.\/bittery update/);
		assert.match(stderr, /\.\/bittery address/);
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

test("an update changes both images and keeps the address and what somebody changed", () => {
	install(withoutQuestions, ({ target, read, bittery, docker }) => {
		const before = read(".env");
		const own = `${read("Caddyfile")}\n# mine\n`;
		writeFileSync(join(target, "Caddyfile"), own);
		const { status, stdout } = bittery("update", "0.7.0");
		assert.equal(status, 0, stdout);
		assert.equal(
			read(".env"),
			before.replace("BITTERY_RELEASE=0.6.0", "BITTERY_RELEASE=0.7.0"),
		);
		assert.equal(read("Caddyfile"), own);
		assert.match(stdout, /You have changed Caddyfile/);
		assert.match(docker(), /compose pull\ncompose up -d\n$/);
		assert.notEqual(bittery("update", "latest").status, 0);
	});
});

test("an update starts Caddy again only when its file is another one", () => {
	install(withoutQuestions, ({ target, read, bittery, docker }) => {
		assert.equal(bittery("update", "0.7.0").status, 0);
		assert.doesNotMatch(docker(), /compose restart/);
		assert.equal(bittery("update", "0.8.0").status, 0);
		assert.match(read("Caddyfile"), /# new\n$/);
		assert.match(docker(), /compose up -d\ncompose restart caddy\n$/);
		const left = readdirSync(target).sort();
		assert.deepEqual(left, [
			".env",
			"Caddyfile",
			"bittery",
			"docker-compose.yml",
		]);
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
