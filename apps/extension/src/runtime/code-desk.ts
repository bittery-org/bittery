/** Sets up one-time codes from the QR code of a page. The picture and what is in it stay here. */

import type {
	LoginForPage,
	RuntimeClient,
} from "@bittery/client-runtime/client";
import type {
	ItemEditGuard,
	ItemProjection,
	VaultProjection,
} from "@bittery/client-runtime/protocol";
import type { CodeLogin, CodeStep } from "./list-messages";
import { faceOf, ready } from "./store";
import { whoseOf } from "./whose";

type Client = Pick<
	RuntimeClient,
	"session" | "items" | "readTotpLink" | "setLoginCode"
>;

/** A login that has no codes yet, and that this person may change. */
export interface CodeTarget extends CodeLogin {
	guard?: ItemEditGuard | null;
	accountId: string;
	itemId: string;
}

/** What the page showed, and for whom it says that it is. */
export interface PageCode {
	link: string;
	step: CodeStep;
}

async function look(
	client: Client,
	{ accountId, itemId }: LoginForPage,
): Promise<{ item?: ItemProjection; vault?: VaultProjection }> {
	const items = await ready(client.items(accountId), (it) =>
		it.state === "ready" ? it.value : it.state === "failed" ? null : undefined,
	);
	const item = items?.items.find((it) => it.itemId === itemId);
	const vault = items?.vaults.find((it) => it.vaultId === item?.vaultId);
	return { item, vault };
}

/** Those that make one-time codes. */
export async function withCodes(
	client: Client,
	logins: readonly LoginForPage[],
): Promise<LoginForPage[]> {
	const seen = await Promise.all(logins.map((it) => look(client, it)));
	return logins.filter((_, at) => seen[at]?.item?.hasTotp);
}

/** Nothing while a login has codes already: then those are what somebody wants at this field. */
export async function targetsFor(
	client: Client,
	logins: readonly LoginForPage[],
): Promise<CodeTarget[]> {
	if ((await withCodes(client, logins)).length > 0) return [];
	const found = await Promise.all(
		logins.map(async (login) => {
			const { item, vault } = await look(client, login);
			if (!login.isExact || item?.data.category !== "login" || !vault)
				return [];
			if (vault.role === "read-only" || item.unsaved) return [];
			const { accountId, itemId } = login;
			const { title, username } = item.data.data;
			const target: Omit<CodeTarget, "account"> = {
				guard: item.editGuard,
				accountId,
				itemId,
				title,
				userName: username ?? "",
				vaultName: vault.name,
				vault: faceOf(vault),
				otherPeople: Math.max(vault.members.length - 1, 0),
			};
			return [target];
		}),
	);
	const targets = found.flat();
	const whose = whoseOf(
		client.session().getSnapshot().accounts,
		targets,
		({ title, userName, vaultName }) =>
			JSON.stringify([title, userName, vaultName]),
	);
	return targets.map((it, at) => ({ ...it, account: whose[at] ?? null }));
}

/** `null` when there is no code on the page, or one that is for something else. */
export async function readCode(
	client: Client,
	picture: string | null,
	targets: readonly CodeTarget[],
	read: (picture: string) => Promise<string | null> = readPicture,
): Promise<PageCode | null> {
	const link = picture && (await read(picture));
	const setup = link ? await client.readTotpLink(link) : null;
	if (!link || !setup) return null;
	const name = setup.accountName?.toLowerCase();
	const named = targets.filter((it) => it.userName.toLowerCase() === name);
	const [meant] =
		targets.length === 1 ? targets : named.length === 1 ? named : [];
	const chosen = meant ? targets.indexOf(meant) : null;
	return { link, step: { type: "confirm", chosen } };
}

async function readPicture(picture: string): Promise<string | null> {
	const { default: decodeQR } = await import("qr/decode.js");
	const encoded = picture.split(",")[1];
	if (!encoded) throw new Error("The browser returned no picture.");
	const bytes = Uint8Array.from(atob(encoded), (c) => c.charCodeAt(0));
	const image = await createImageBitmap(new Blob([bytes]));
	const { width, height } = image;
	const context = new OffscreenCanvas(width, height).getContext("2d");
	if (!context) return null;
	context.drawImage(image, 0, 0);
	image.close();
	try {
		return decodeQR(context.getImageData(0, 0, width, height));
	} catch {
		return null;
	}
}
