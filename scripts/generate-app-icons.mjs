// Writes the symbols of Web, Desktop and the Extension from the b that `packages/ui` draws. The phones make
// theirs from the same drawing when they are built.
//
//     pnpm generate:app-icons
import { execFileSync } from "node:child_process";
import { copyFile, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { createRequire } from "node:module";
import os from "node:os";
import path from "node:path";

const root = path.resolve(import.meta.dirname, "..");
const { chromium } = createRequire(path.join(root, "apps/web/package.json"))(
	"@playwright/test",
);

const VIOLET = "#5a3fd0";
/** Shows on a light toolbar and on a dark one. */
const TOOLBAR_VIOLET = "#7c63f0";
/** The rounded square of Apple, on 256. */
const TILE =
	"M90 0H166C195 0 209 0 223 7.5C234 13.3 242.7 22 248.5 33C256 47 256 61 256 90V166C256 195 256 209 248.5 223C242.7 234 234 242.7 223 248.5C209 256 195 256 166 256H90C61 256 47 256 33 248.5C22 242.7 13.3 234 7.5 223C0 209 0 195 0 166V90C0 61 0 47 7.5 33C13.3 22 22 13.3 33 7.5C47 0 61 0 90 0Z";

const drawing = await readFile(
	path.join(root, "packages/ui/src/components/wordmark.tsx"),
	"utf8",
);
const [, sign] = /path: "([^"]+)"/.exec(drawing);

/** The b in the middle of 256, `height` of it high. */
function letter(color, height) {
	const scale = (height * 256) / 102;
	const x = 128 - (79 * scale) / 2;
	const y = 128 - (102 * scale) / 2;
	return `<path fill="${color}" transform="translate(${x} ${y}) scale(${scale})" d="${sign}"/>`;
}
const svg = (content) =>
	`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256">${content}</svg>\n`;

const tile = `<path fill="${VIOLET}" d="${TILE}"/>${letter("#fff", 0.685)}`;
const app = svg(tile);
/** macOS wants room around it for the shadow: 824 of 1024. */
const mac = svg(
	`<g transform="translate(25 25) scale(${824 / 1024})">${tile}</g>`,
);
/** The system cuts the shape, and takes up to a tenth away on each side. */
const full = (height) =>
	svg(`<path fill="${VIOLET}" d="M0 0H256V256H0Z"/>${letter("#fff", height)}`);
const bare = svg(letter(TOOLBAR_VIOLET, 0.94));

const work = await mkdtemp(path.join(os.tmpdir(), "bittery-icons-"));
const browser = await chromium.launch();
try {
	const page = await browser.newPage();
	const png = async (source, size, file) => {
		await page.setViewportSize({ width: size, height: size });
		await page.setContent(
			`<style>*{margin:0}svg{display:block;width:100vw}</style>${source}`,
		);
		await page.screenshot({ path: file, omitBackground: true });
	};

	const web = path.join(root, "apps/web/public");
	await writeFile(path.join(web, "favicon.svg"), app);
	await png(app, 96, path.join(web, "favicon-96x96.png"));
	await png(full(0.6), 180, path.join(web, "apple-touch-icon.png"));
	for (const size of [192, 512])
		await png(
			full(0.55),
			size,
			path.join(web, `web-app-manifest-${size}x${size}.png`),
		);

	const extension = path.join(root, "apps/extension/icons");
	// The small ones stand in the toolbar, the large ones on the page of the extensions.
	for (const size of [16, 32])
		await png(bare, size, path.join(extension, `icon-${size}.png`));
	for (const size of [48, 128])
		await png(app, size, path.join(extension, `icon-${size}.png`));

	const desktop = path.join(root, "apps/desktop/src-tauri/icons");
	const convert = async (source, files) => {
		const drawn = path.join(work, "app.png");
		await png(source, 1024, drawn);
		execFileSync(
			"pnpm",
			["--filter", "desktop", "exec", "tauri", "icon", drawn, "-o", work],
			// On Windows pnpm is a script, which only a shell can start.
			{ cwd: root, stdio: "ignore", shell: process.platform === "win32" },
		);
		for (const [from, to] of files) await copyFile(path.join(work, from), to);
	};
	await convert(mac, [["icon.icns", path.join(desktop, "icon.icns")]]);
	await convert(app, [
		...["32x32.png", "128x128.png", "128x128@2x.png", "icon.ico"].map(
			(name) => [name, path.join(desktop, name)],
		),
		["icon.ico", path.join(web, "favicon.ico")],
	]);
} finally {
	await browser.close();
	await rm(work, { recursive: true, force: true });
}
