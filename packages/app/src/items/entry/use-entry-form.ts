import {
	detectCardBrand,
	getCardBrandDisplayName,
} from "@bittery/shared/credit-card";
import type {
	DecryptedItemData,
	PublicDecryptedItemData,
} from "@bittery/shared/types";
import { createContext, useContext, useState } from "react";
import {
	type Draft,
	type FileChanges,
	fileChangesOf,
	isChanged,
	isContentChanged,
	itemDataOf,
	type Problem,
	problemIn,
	type TextName,
	withCodeSetup,
} from "./draft";
import { isWebsite, type Naming } from "./naming";

interface FormStart {
	start: Draft;
	/** The Item as it was. Nothing for a new one. */
	before?: Partial<PublicDecryptedItemData>;
	/** Lets the name and the website of a new Item complete each other. */
	naming?: Naming;
	/** What is known from the beginning, so that no guess takes its place. */
	known?: readonly TextName[];
}

/** What somebody writes about one Item, new or not. */
export function useEntryForm({
	start: first,
	before,
	naming,
	known = [],
}: FormStart) {
	const [start, setStart] = useState(first);
	const [draft, setDraft] = useState(start);
	const [fresh, setFresh] = useState<string | null>(null);
	const [problem, setProblem] = useState<Problem | null>(null);
	/** What somebody has written themselves. Bittery does not change it any more. */
	const [own, setOwn] = useState(known);
	const isNew = before === undefined;

	return {
		draft,
		isNew,
		/** The line that somebody has just added or brought back. It takes the focus. */
		fresh,
		problem,
		isChanged: isChanged(draft, start, before),
		change: (
			update: (draft: Draft) => Draft,
			nowFresh: string | null = null,
		) => {
			setDraft(update);
			setFresh(nowFresh);
		},
		write: (name: TextName, value: string) => {
			if (name === problem) setProblem(null);
			const isOwn = value !== "";
			setOwn([
				...own.filter((each) => each !== name),
				...(isOwn ? [name] : []),
			]);
			setDraft((now) => {
				const setup = name === "totpSecret" && withCodeSetup(now, value);
				if (setup) return setup;
				const text = { ...now.text, [name]: value };
				if (naming)
					for (const [other, guess] of guesses(now, name, value, naming, text))
						if (!own.includes(other)) text[other] = guess;
				return { ...now, text };
			});
		},
		/** Once somebody goes on: a website written as the name is both. */
		finishName: () => {
			if (naming) setDraft((now) => withWebsiteAsName(now, naming, own));
		},
		/** What to save, or nothing if a line is not right yet. */
		finish: (): Draft | null => {
			const finished = naming ? withWebsiteAsName(draft, naming, own) : draft;
			const found = problemIn(finished, isNew ? null : start);
			setDraft(finished);
			setProblem(found);
			return found ? null : finished;
		},
		start,
		/** Another kind of Item. What somebody has written so far goes along as far as it fits. */
		startOver: (nextStart: Draft, nextDraft: Draft) => {
			setStart(nextStart);
			setDraft(nextDraft);
			setProblem(null);
			setOwn(nextDraft.text.title ? ["title"] : []);
		},
		/** What the Server has done already, whatever becomes of the rest of the form. */
		files: {
			stored: (id: string, storedId: string) => {
				const asStored = (files: Draft["files"]) =>
					files.map(({ file, ...each }) =>
						each.id === id ? { ...each, id: storedId } : { ...each, file },
					);
				setStart((now) => {
					const stored = draft.files.filter((each) => each.id === id);
					return { ...now, files: [...now.files, ...asStored(stored)] };
				});
				setDraft((now) => ({ ...now, files: asStored(now.files) }));
			},
			removed: (id: string) => {
				const without = (now: Draft) => ({
					...now,
					files: now.files.filter((each) => each.id !== id),
				});
				setStart(without);
				setDraft(without);
			},
		},
		changeOf: (finished: Draft): ItemChange => ({
			data:
				isNew || isContentChanged(finished, start, before)
					? itemDataOf(finished, before)
					: null,
			files: fileChangesOf(finished, start),
			vaultId: finished.vaultId,
		}),
	};
}

/** What somebody has changed in an Item. */
export interface ItemChange {
	/** Nothing if only the files or the Vault of one that was there are others now. */
	data: DecryptedItemData | null;
	files: FileChanges;
	vaultId: string;
}

/** Hears what the Server has done with the files, one by one. */
export type FileProgress = EntryForm["files"];

export type EntryForm = ReturnType<typeof useEntryForm>;

function withWebsiteAsName(
	draft: Draft,
	naming: Naming,
	own: readonly TextName[],
): Draft {
	const { title, url } = draft.text;
	if (draft.category !== "login" || !isWebsite(title)) return draft;
	return {
		...draft,
		text: {
			...draft.text,
			title: naming.nameFor(title),
			url: own.includes("url") ? url : naming.websiteFor(title),
		},
	};
}

/** What one line says about another one. */
function guesses(
	{ category }: Draft,
	name: TextName,
	value: string,
	naming: Naming,
	text: Draft["text"],
): [TextName, string][] {
	if (category === "login") {
		if (name === "title" && !isWebsite(value))
			return [["url", naming.websiteFor(value)]];
		if (name === "url") return [["title", naming.nameFor(value)]];
	}
	if (category === "credit-card" && name === "cardNumber") {
		const digits = value.replace(/\D/g, "");
		const brand = detectCardBrand(digits);
		if (brand === "unknown") return [["title", ""]];
		const end = digits.length > 14 ? ` ${digits.slice(-4)}` : "";
		return [["title", getCardBrandDisplayName(brand) + end]];
	}
	if (category === "identity") {
		if (name === "title") {
			const words = value.trim().split(/\s+/);
			return [
				["lastName", words.length > 1 ? (words.pop() ?? "") : ""],
				["firstName", words.join(" ")],
			];
		}
		if (name === "firstName" || name === "lastName")
			return [["title", `${text.firstName} ${text.lastName}`.trim()]];
	}
	return [];
}

const EntryContext = createContext<EntryForm | null>(null);
export const EntryProvider = EntryContext.Provider;

/** The form that a line belongs to. */
export function useEntry(): EntryForm {
	const entry = useContext(EntryContext);
	if (!entry) throw new Error("A line needs an EntryForm around it.");
	return entry;
}
