import type { ImportItemDraft } from "@bittery/client-runtime/client";
import { asShortForm, isShortFormFine } from "../vaults/short-form-text";

/** What nearly every title of a Vault begins with, like the "AB · " of "AB · Lindenhof". */
export interface FoundShortForm {
	/** As it stands in the titles. */
	beginning: string;
	separator: string;
	/** As it would stand at the Vault. */
	shortForm: string;
	/** The titles without it, as far as that changes them. */
	titles: string[];
}

/** Fewer titles can begin the same by chance. */
const ENOUGH = 5;
/** An address like `https://example.com` begins with no short form. */
const BEGINNING = /^([^\s·\-|:_]{2,5})\s*([·\-|:_])(?!\/\/)\s*/u;

const titleOf = ({ draft }: ImportItemDraft) => draft.data.title;

/** The short form that most titles begin with, if there is one. */
export function findShortForm(
	items: readonly ImportItemDraft[],
): FoundShortForm | null {
	const counts = new Map<string, number>();
	let most: [string, string] | null = null;
	let count = 0;
	for (const item of items) {
		const [, beginning, separator] = BEGINNING.exec(titleOf(item)) ?? [];
		if (!beginning || !separator) continue;
		const key = beginning + separator;
		const next = (counts.get(key) ?? 0) + 1;
		counts.set(key, next);
		if (next > count) {
			count = next;
			most = [beginning, separator];
		}
	}
	if (!most || count < ENOUGH || count <= items.length / 2) return null;
	const [beginning, separator] = most;
	const shortForm = asShortForm(beginning);
	if (!shortForm || !isShortFormFine(shortForm)) return null;
	const titles = items
		.filter((item) => titleOf(item) !== cut(titleOf(item), most))
		.map((item) => cut(titleOf(item), most));
	return titles.length > 0 ? { beginning, separator, shortForm, titles } : null;
}

/** The Items with titles that do not begin with it any more. */
export const withoutShortForm = (
	items: readonly ImportItemDraft[],
	{ beginning, separator }: FoundShortForm,
): ImportItemDraft[] =>
	items.map((item) => ({
		...item,
		draft: {
			...item.draft,
			data: {
				...item.draft.data,
				title: cut(titleOf(item), [beginning, separator]),
			},
		} as ImportItemDraft["draft"],
	}));

/** A title that would be empty stays as it is. */
function cut(title: string, [beginning, separator]: [string, string]): string {
	const found = BEGINNING.exec(title);
	if (found?.[1] !== beginning || found[2] !== separator) return title;
	return title.slice(found[0].length).trim() || title;
}
