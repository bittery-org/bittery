import { getDomainFromUrl } from "@bittery/shared/favicon";
import { plain, wordsOf } from "@bittery/ui";
import type { Item } from "./items-provider";
import { accountOf } from "./steps";

const key = (title: string) => title.toLowerCase();
const keyInVault = (vaultId: string, title: string) =>
	`${vaultId}/${key(title)}`;

/** A server, not a website of its own: its address does not tell whose it is. */
const SERVICE = /^(mail|ftp|sftp|ssh|db)\./;

/** What stands beside the name. Several Items called "WordPress" need the one thing that differs. */
export class ItemNames {
	private readonly count = new Map<string, number>();
	private readonly inVault = new Map<string, number>();

	constructor(items: readonly Item[]) {
		for (const item of items) {
			const name = key(item.title);
			this.count.set(name, (this.count.get(name) ?? 0) + 1);
			const there = keyInVault(item.vaultId, item.title);
			this.inVault.set(there, (this.inVault.get(there) ?? 0) + 1);
		}
	}

	hasTitleInVault(vaultId: string, title: string): boolean {
		return this.inVault.has(keyInVault(vaultId, title));
	}

	hasTwin(item: Item): boolean {
		return (this.count.get(key(item.title)) ?? 0) > 1;
	}

	/** Then not even the Vault tells them apart. */
	hasTwinInVault(item: Item): boolean {
		return (this.inVault.get(keyInVault(item.vaultId, item.title)) ?? 0) > 1;
	}

	/** The user name, or the website if it says more than the name does. */
	detail(item: Item): string {
		const account = accountOf(item);
		const website = item.url ? (getDomainFromUrl(item.url) ?? "") : "";
		const saysMore =
			item.category === "login" &&
			website !== "" &&
			!SERVICE.test(website) &&
			!plain(website).includes(wordsOf(item.title)[0] ?? "");
		return this.hasTwin(item) && saysMore ? website : account || website;
	}

	/** The other one of the two, where there is room for it. */
	other(item: Item): string {
		const account = accountOf(item);
		return this.hasTwin(item) && this.detail(item) !== account ? account : "";
	}
}
