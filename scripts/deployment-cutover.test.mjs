import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
	chmodSync,
	mkdtempSync,
	readFileSync,
	rmSync,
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
		assert.match(caddyfile, /handle \/api\/\*/);
		assert.match(caddyfile, /handle \/api\/v1\/sync\/events/);
		assert.match(caddyfile, /flush_interval -1/);
		assert.doesNotMatch(caddyfile, /handle \/rpc/);
		assert.doesNotMatch(caddyfile, /handle \/sync\/\*/);
		assert.match(caddyfile, /handle \/healthz/);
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
[ "$2" = ps ] && echo "(healthy)"
exit 0
`;
const FINDS_NOTHING = "#!/bin/sh\nexit 1\n";
const CURL = `#!/bin/sh
while [ "$1" != -o ]; do shift; done
: > "$2"
`;

function install(run) {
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
		const { status } = run(target, {
			env: { ...process.env, PATH: `${directory}:${process.env.PATH}` },
			timeout: 20_000,
		});
		assert.equal(status, 0);
		return readFileSync(join(target, ".env"), "utf8");
	} finally {
		rmSync(directory, { recursive: true, force: true });
	}
}

test("the documented one-line command asks its questions in the terminal", () => {
	const script = resolve(repositoryRoot, "deploy/install.sh");
	const written = install((target, options) => {
		const answers = `bittery.example.com\n0.6.0\n\n${target}\n`;
		const program = ["-c", IN_A_TERMINAL, script, answers];
		return spawnSync("python3", program, options);
	});
	assert.match(written, /^DOMAIN=bittery\.example\.com$/m);
	assert.match(written, /^BITTERY_RELEASE=0\.6\.0$/m);
});

test("the installer runs without anybody to ask", () => {
	const written = install((target, options) =>
		spawnSync(
			"bash",
			[
				resolve(repositoryRoot, "deploy/install.sh"),
				...["--domain", "bittery.example.com"],
				...["--release", "0.6.0", "--install-dir", target],
			],
			{ ...options, input: "", detached: true },
		),
	);
	assert.match(written, /^DOMAIN=bittery\.example\.com$/m);
});
