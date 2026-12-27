// Run from the Server's ignored recipient_behind_caddy test. All network endpoints,
// the key trusted by the disposable browser and the Caddy data belong to this run.
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";

import {
	mkdirSync,
	mkdtempSync,
	readFileSync,
	rmSync,
	writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { firefox } from "@playwright/test";

const upstream = process.argv[2] ?? "57251";
assert.ok(["57251", "57252"].includes(upstream));
const link = readFileSync(0, "utf8");
const { origin, pathname } = new URL(link);
assert.equal(origin, "https://share.example.test:57253");
const work = mkdtempSync(join(tmpdir(), "bittery-share-"));
let proxy;
let browser;
let stage = "preparing the temporary certificate";
try {
	const run = (binary, ...args) =>
		execFileSync(binary, args, { cwd: work, stdio: "ignore" });
	run(
		"openssl",
		"req",
		"-x509",
		"-newkey",
		"rsa:2048",
		"-nodes",
		"-days",
		"1",
		"-subj",
		"/CN=Bittery temporary test root",
		"-addext",
		"basicConstraints=critical,CA:TRUE",
		"-keyout",
		"root.key",
		"-out",
		"root.pem",
	);
	run(
		"openssl",
		"req",
		"-new",
		"-newkey",
		"rsa:2048",
		"-nodes",
		"-subj",
		"/CN=share.example.test",
		"-keyout",
		"key.pem",
		"-out",
		"site.csr",
	);
	writeFileSync(
		join(work, "extensions"),
		"subjectAltName=DNS:share.example.test\nbasicConstraints=critical,CA:FALSE\nextendedKeyUsage=serverAuth\n",
	);
	run(
		"openssl",
		"x509",
		"-req",
		"-in",
		"site.csr",
		"-CA",
		"root.pem",
		"-CAkey",
		"root.key",
		"-CAcreateserial",
		"-days",
		"1",
		"-extfile",
		"extensions",
		"-out",
		"cert.pem",
	);
	stage = "trusting only the test root in a fresh Firefox profile";
	const profile = join(work, "firefox");
	mkdirSync(profile);
	const certutil = process.env.NSS_CERTUTIL ?? "certutil";
	const database = `sql:${profile}`;
	run(certutil, "-N", "-d", database, "--empty-password");
	run(
		certutil,
		"-A",
		"-d",
		database,
		"-n",
		"Test CA",
		"-t",
		"C,,",
		"-i",
		"root.pem",
	);
	writeFileSync(
		join(work, "Caddyfile"),
		`{
    admin off
    auto_https off
    skip_install_trust
}
https://share.example.test:57253 {
    bind 127.0.0.1
    tls cert.pem key.pem
    encode gzip
    reverse_proxy 127.0.0.1:${upstream}
}
`,
	);
	stage = "starting the local HTTPS proxy";
	proxy = spawn("caddy", ["run", "--config", "Caddyfile"], {
		cwd: work,
		env: {
			PATH: process.env.PATH,
			HOME: work,
			XDG_CONFIG_HOME: work,
			XDG_DATA_HOME: work,
		},
		stdio: "ignore",
	});
	// An ordinary HTTPS request verifies the isolated test certificate and hostname.
	for (let i = 0; ; i++) {
		if (proxy.exitCode !== null) throw new Error("Caddy did not start");
		try {
			const status = execFileSync(
				"curl",
				[
					"-s",
					"--noproxy",
					"*",
					"--cacert",
					"root.pem",
					"--resolve",
					"share.example.test:57253:127.0.0.1",
					"-o",
					"/dev/null",
					"-w",
					"%{http_code}",
					`${origin}/api/meta`,
				],
				{ cwd: work, encoding: "utf8" },
			);
			assert.equal(status, "404");
			break;
		} catch (error) {
			if (i >= 100) throw error;
			await delay(100);
		}
	}
	stage = "launching the test browser";
	browser = await firefox.launchPersistentContext(profile, {
		locale: "en-US",
		firefoxUserPrefs: {
			"network.dns.localDomains": "share.example.test",
			"network.trr.mode": 5,
			"network.proxy.type": 1,
			"network.proxy.no_proxies_on": "share.example.test",
			"network.proxy.http": "127.0.0.1",
			"network.proxy.http_port": 57258,
			"network.proxy.ssl": "127.0.0.1",
			"network.proxy.ssl_port": 57258,
		},
	});
	const page = await browser.newPage();
	let compressed = false;
	page.on("response", (response) => {
		if (new URL(response.url()).pathname === "/recipient/index_bg.wasm")
			compressed = response.headers()["content-encoding"] === "gzip";
	});
	const seen = new Set();
	let unexpected = false;
	page.on("pageerror", () => {
		unexpected = true;
	});
	page.on("request", (request) => {
		const url = new URL(request.url());
		if (
			url.origin !== origin ||
			request.url().includes("#") ||
			request.headers().authorization ||
			request.headers()["bittery-door"]
		)
			unexpected = true;
		seen.add(`${request.method()} ${url.pathname}`);
	});
	const api = pathname.replace("/share/", "/api/v1/public/share-links/");
	stage = "loading the recipient page";
	await page.goto(link);
	await page.getByTestId("share-reveal-button").click();
	stage = "decrypting the item";
	await page.getByRole("heading", { name: "Synthetic login" }).waitFor();
	stage = "reloading the one-time link";
	await page.reload();
	await page
		.getByRole("heading", { name: "This link was already opened" })
		.waitFor();
	stage = "checking the request inventory";
	for (const required of [
		`GET ${pathname}`,
		`GET ${api}`,
		`POST ${api}/accesses`,
		"GET /recipient/recipient.js",
		"GET /recipient/recipient.css",
		"GET /recipient/index_bg.wasm",
	]) {
		assert.ok(seen.delete(required), "missing recipient request");
	}
	for (const entry of seen)
		assert.ok(
			/^GET \/recipient\/(InterVariable|GeistMono-Latin(Ext)?)\.woff2$/.test(
				entry,
			),
			"unnecessary recipient request",
		);
	assert.ok(compressed, "the proxy did not compress the recipient WASM");
	assert.ok(!unexpected, "unexpected origin, credentials or page error");
	console.log(
		"Recipient decrypted a one-time link through Caddy, saw it closed on reload and used only the share origin.",
	);
} catch {
	// A Playwright error can include the entire navigation URL.
	console.error(`Recipient test failed while ${stage}.`);
	process.exitCode = 1;
} finally {
	await browser?.close();
	proxy?.kill();
	rmSync(work, { recursive: true, force: true });
}
