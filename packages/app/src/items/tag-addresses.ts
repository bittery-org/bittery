/**
 * What stands for a tag in the address of its page. The name is secret: it would reach the log of the
 * Server with a reload, and stay in the history and on the page to unlock. So the address has a word that
 * says nothing, and only the open Account knows which tag it means. After a Lock or a reload nobody does.
 */
export class TagAddresses {
	readonly #tags = new Map<string, string>();
	readonly #words = new Map<string, string>();

	wordFor(tag: string): string {
		const known = this.#words.get(tag);
		if (known) return known;
		const word = crypto.randomUUID();
		this.#words.set(tag, word);
		this.#tags.set(word, tag);
		return word;
	}

	tagOf(word: string | undefined): string | undefined {
		return word === undefined ? undefined : this.#tags.get(word);
	}
}
