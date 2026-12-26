const LONGEST = 5;

/** What somebody writes or what a file says, as a short form can stand at a Vault. */
export const asShortForm = (text: string) =>
	text
		.normalize("NFC")
		.toUpperCase()
		.replace(/[^\p{L}\p{N}]/gu, "")
		.slice(0, LONGEST);

/** Nothing is fine, and one letter is not enough to find something with. */
export const isShortFormFine = (text: string) => text.length !== 1;
