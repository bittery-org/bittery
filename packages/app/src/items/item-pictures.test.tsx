import { afterEach, beforeEach, expect, mock, test } from "bun:test";
import { cleanup, render, waitFor } from "@testing-library/react";

mock.module("@bittery/client-runtime/react", () => ({
	useRuntimeItemsView: () => ({
		items: [],
		trashedItems: [],
		listedItems: [],
		vaults: [],
		hidesWebsiteIcons: false,
	}),
}));
const { ItemTile } = await import("./item-tile");
const { ItemsProvider } = await import("./items-provider");
const { PlatformProvider } = await import("../platform");
const { VaultSign } = await import("../vaults/vault-look");

const SERVER = "https://home.test";
const DRAWN = "data:image/png;base64,ZHJhd24=";
let asked: string[] = [];

/** A browser that loads every picture, and says for which it asked the Server. */
class LoadedImage {
	onload?: () => void;
	naturalWidth = 48;
	naturalHeight = 48;
	crossOrigin = "";
	set src(address: string) {
		asked.push(address);
		queueMicrotask(() => this.onload?.());
	}
}

const { Image } = globalThis;
const canvas = window.HTMLCanvasElement.prototype;
const { getContext, toDataURL } = canvas;
beforeEach(() => {
	asked = [];
	globalThis.Image = LoadedImage as never;
	canvas.getContext = (() => ({
		drawImage() {},
		getImageData: () => ({
			data: new Uint8ClampedArray(48 * 48 * 4).fill(200),
		}),
	})) as never;
	canvas.toDataURL = () => DRAWN;
});
afterEach(() => {
	cleanup();
	globalThis.Image = Image;
	Object.assign(canvas, { getContext, toDataURL });
});

const bank = { title: "Bank", category: "login", url: "bank.test" } as never;
const team = {
	color: "teal",
	imageUrl: `${SERVER}/cdn/vaults/1/sign`,
} as const;

/** The list of an open Account. */
const open = (rows: number) =>
	render(
		<PlatformProvider platform={{ serverUrl: SERVER } as never}>
			<ItemsProvider>
				{Array.from({ length: rows }, (_, row) => (
					<div key={String(row)}>
						<ItemTile item={bank} />
						<VaultSign vault={team} />
					</div>
				))}
			</ItemsProvider>
		</PlatformProvider>,
	);
const shown = (page: ReturnType<typeof open>) =>
	[...page.container.querySelectorAll("img")].map((image) => image.src);

test("a long list asks the Server once for each picture, and no element names an address", async () => {
	const page = open(50);
	await waitFor(() => expect(shown(page)).toHaveLength(100));
	expect(new Set(shown(page))).toEqual(new Set([DRAWN]));
	expect(asked.sort()).toEqual([
		`${SERVER}/cdn/vaults/1/sign`,
		`${SERVER}/favicon/bank.test`,
	]);
});

test("nothing of a picture is left after a Lock", async () => {
	const page = open(1);
	await waitFor(() => expect(shown(page)).toHaveLength(2));
	page.unmount();
	asked = [];

	const again = open(1);
	expect(shown(again)).toEqual([]);
	await waitFor(() => expect(asked).toHaveLength(2));
});

test("a picture that arrives after the Lock is not kept", async () => {
	open(1).unmount();
	await Promise.resolve();
	asked = [];
	const again = open(1);
	expect(shown(again)).toEqual([]);
	await waitFor(() => expect(asked).toHaveLength(2));
});
