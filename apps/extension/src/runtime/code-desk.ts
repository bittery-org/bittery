/** Sets up one-time codes from the QR code of a page. The picture and what is in it stay here. */

import type {
	LoginForPage,
	RuntimeClient,
} from "@bittery/client-runtime/client";
import type { CodeLogin, CodeStep } from "./list-messages";
import { ready } from "./store";

type Client = Pick<RuntimeClient, "items" | "readTotpLink" | "setLoginCode">;

/** A login that has no codes yet, and that this person may change. */
export interface CodeTarget extends CodeLogin {
	accountId: string;
	itemId: string;
}

/** What the page showed, and for whom it says that it is. */
export interface PageCode {
	link: string;
	step: CodeStep;
}

/** Nothing while a login has codes already: then those are what somebody wants at this field. */
export async function targetsFor(
	client: Client,
	logins: readonly LoginForPage[],
): Promise<CodeTarget[]> {
	const found = await Promise.all(
		logins.map(async ({ accountId, itemId, isExact }) => {
			const items = await ready(client.items(accountId), (it) =>
				it.state === "ready"
					? it.value
					: it.state === "failed"
						? null
						: undefined,
			);
			const item = items?.items.find((it) => it.itemId === itemId);
			const vault = items?.vaults.find((it) => it.vaultId === item?.vaultId);
			if (item?.data.category !== "login" || !vault) return null;
			const { title, username } = item.data.data;
			const target: CodeTarget = {
				accountId,
				itemId,
				title,
				userName: username ?? "",
				vaultName: vault.name,
				otherPeople: Math.max(vault.members.length - 1, 0),
			};
			const mayChange = isExact && vault.role !== "read-only" && !item.unsaved;
			return { target, mayChange, hasCode: item.hasTotp === true };
		}),
	);
	if (found.some((it) => it?.hasCode)) return [];
	return found.flatMap((it) => (it?.mayChange ? [it.target] : []));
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
	const named = targets.findIndex((it) => it.userName.toLowerCase() === name);
	const chosen = targets.length === 1 ? 0 : named === -1 ? null : named;
	return { link, step: { type: "confirm", chosen } };
}

async function readPicture(picture: string): Promise<string | null> {
	const { default: decodeQR } = await import("qr/decode.js");
	const image = await createImageBitmap(await (await fetch(picture)).blob());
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
