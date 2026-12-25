import type { ItemSuggestions } from "@bittery/client-runtime/client";
import type { WrittenLine } from "@bittery/client-runtime/protocol";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import type {
	DecryptedItemData,
	ItemCategory,
	PublicDecryptedItemData,
} from "@bittery/shared/types";
import {
	createContext,
	useContext,
	useEffect,
	useEffectEvent,
	useRef,
	useState,
	useSyncExternalStore,
} from "react";
import type { Item } from "../items-provider";
import {
	type Draft,
	type FileChanges,
	fileChangesOf,
	isContentChanged,
	itemDataOf,
	type Problem,
	removedPasskeysOf,
	type TextName,
	withCategory,
	withCodeSetup,
} from "./draft";
import { useKeptOverLock } from "./kept-draft";
import { Writing } from "./writing";

interface FormStart {
	accountId: string;
	start: Draft;
	/** The Item as it was. Nothing for a new one, whose lines complete each other. */
	before?: Partial<PublicDecryptedItemData>;
	/** What is known from the beginning, so that no guess takes its place. */
	known?: readonly TextName[];
	/** Where somebody holds what is written, for a form that may be taken down and drawn again. */
	kept?: { current: Writing | null };
	/** The Item that the form is for, or `null` for a new one. Without it a Lock ends what is written. */
	outlivesLock?: Item | null;
	/** How long somebody has to pause before Core keeps it. */
	keepAfterMs?: number;
}

type Guess = Partial<Record<TextName, string>>;

/** What somebody writes about one Item, new or not. */
export function useEntryForm({
	accountId,
	start: first,
	before,
	known,
	kept,
	outlivesLock,
	keepAfterMs = 1_000,
}: FormStart) {
	const runtime = useRuntimeClient();
	const [writing] = useState(() => {
		const writing = kept?.current ?? new Writing(first, before, known);
		if (kept) kept.current = writing;
		return writing;
	});
	const { start, draft, fresh, problem, isSaving } = useSyncExternalStore(
		writing.subscribe,
		writing.now,
	);
	useKeptOverLock(writing, accountId, outlivesLock, keepAfterMs);
	const [usernames, setUsernames] = useState<readonly string[]>([]);
	/** The last question to Core. The answer to an older one does not count any more. */
	const asked = useRef<Promise<unknown>>(undefined);
	/** What a website in the line for the name becomes once somebody goes on. */
	const onceDone = useRef<Guess | null>(null);
	const isNew = before === undefined;

	const set = (update: (draft: Draft) => Draft) =>
		writing.set({ draft: update(writing.now().draft) });
	const setStart = (update: (start: Draft) => Draft) =>
		writing.set({ start: update(writing.now().start) });
	const setProblem = (problem: Problem | null) => writing.set({ problem });
	const write = (text: Guess) =>
		set((draft) => ({ ...draft, text: { ...draft.text, ...text } }));

	/** The letters stand there at once. Whatever Core says about them comes a moment later. */
	const ask = <Answer>(
		question: Promise<Answer>,
		take: (answer: Answer) => void,
	) => {
		const mine = question.then(
			(answer) => {
				if (asked.current === mine) take(answer);
			},
			// A form works without help.
			() => {},
		);
		asked.current = mine;
	};
	const suggest = (
		written: WrittenLine,
		take: (guess: Guess) => void = write,
	) =>
		ask(
			runtime.suggestItemValues({
				accountId,
				vaultId: writing.now().draft.vaultId,
				written,
			}),
			(answer) => {
				const { own } = writing;
				if (written.line === "loginTitle" && answer.title != null)
					onceDone.current = {
						...guessOf({ website: answer.website }, own),
						title: answer.title,
					};
				else take(guessOf(answer, own));
			},
		);

	const begin = useEffectEvent(() => {
		const { title, url } = first.text;
		if (!isNew || !(title || url)) return;
		suggest(
			title
				? { line: "loginTitle", text: title }
				: { line: "website", text: url },
			(guess) => {
				write(guess);
				// Nobody loses anything that Bittery has filled in by itself.
				setStart((start) => ({ ...start, text: { ...start.text, ...guess } }));
			},
		);
	});
	useEffect(() => begin(), []);

	const { vaultId } = draft;
	useEffect(() => {
		if (!isNew) return;
		let isShown = true;
		runtime.suggestItemValues({ accountId, vaultId, written: null }).then(
			({ usernames }) => isShown && setUsernames(usernames),
			() => {},
		);
		return () => {
			isShown = false;
		};
	}, [runtime, accountId, vaultId, isNew]);

	/** Once somebody goes on: a website written as the name is both. */
	const finishName = async () => {
		await asked.current;
		if (onceDone.current) write(onceDone.current);
		onceDone.current = null;
	};

	const writeLine = (name: TextName, value: string) => {
		if (writing.now().isSaving) return;
		if (name === problem) setProblem(null);
		if (name === "title") onceDone.current = null;
		writing.own = [
			...writing.own.filter((each) => each !== name),
			...(value === "" ? [] : [name]),
		];
		write({ [name]: value });
		if (name === "totpSecret" && /^\s*otpauth:/i.test(value))
			return ask(runtime.readTotpLink(value), (setup) => {
				if (setup && writing.now().draft.text.totpSecret === value)
					set((draft) => withCodeSetup(draft, setup));
			});
		const written = isNew && lineOf(writing.now().draft, name);
		if (written) suggest(written);
	};
	/** Whatever becomes of the form, a password that somebody wanted to save can be found again. */
	const noteMade = ({ category, text }: Draft) => {
		if (category !== "login" || !text.password) return;
		if (text.password !== writing.made) return;
		const { password, url: address } = text;
		runtime
			.noteMadePassword({ accountId, password, address, waitsFor: null })
			.catch(() => {});
	};
	const { isMissingSome } = writing;

	return {
		accountId,
		draft,
		isNew,
		/** Something that somebody wrote for another kind has no place in this one. */
		isMissingSome,
		/** Until somebody chooses one again. */
		hasLostFiles: writing.hasLostFiles && !draft.files.some(({ file }) => file),
		/** The addresses that somebody signs in with most. */
		usernames,
		/** The line that somebody has just added or brought back. It takes the focus. */
		fresh,
		problem,
		isChanged: writing.isChanged,
		/** Nothing can be changed meanwhile. */
		isSaving,
		change: (
			update: (draft: Draft) => Draft,
			nowFresh: string | null = null,
		) => {
			const { draft, problem, isSaving } = writing.now();
			if (isSaving) return;
			const next = update(draft);
			const isElsewhere = next.vaultId !== draft.vaultId;
			writing.set({
				draft: next,
				fresh: nowFresh,
				problem: problem === "vault" && isElsewhere ? null : problem,
			});
		},
		write: writeLine,
		writeMade: (password: string) => {
			if (!writing.now().isSaving) writing.made = password;
			writeLine("password", password);
		},
		finishName,
		/** What to save, or nothing if a line is missing that Core cannot know about. */
		finish: async (): Promise<Draft | null> => {
			await finishName();
			const { draft } = writing.now();
			const { category, text } = draft;
			// To Core an empty key means that the stored one stays, and here somebody has emptied it.
			const isKeyMissing =
				category === "totp" &&
				start.text.totpSecret !== "" &&
				text.totpSecret.trim() === "";
			const missing = isKeyMissing
				? "totpSecret"
				: draft.vaultId
					? null
					: "vault";
			setProblem(missing);
			if (missing) return null;
			noteMade(draft);
			return draft;
		},
		/** Core has refused this line. */
		refuse: setProblem,
		/** Does this with the form as it is. */
		save: async (work: () => Promise<void>) => {
			if (writing.now().isSaving) return;
			writing.set({ isSaving: true });
			try {
				await work();
			} finally {
				writing.set({ isSaving: false });
			}
		},
		start,
		/** Another kind of Item. What Bittery has filled in by itself goes, and it may do so again. */
		chooseKind: (category: ItemCategory) => {
			if (writing.now().isSaving) return;
			asked.current = undefined;
			onceDone.current = null;
			const { own } = writing;
			const guessed = GUESSED.filter((name) => !own.includes(name));
			const blank = Object.fromEntries(guessed.map((name) => [name, ""]));
			setStart((start) => withCategory(start, category));
			set((draft) =>
				withCategory({ ...draft, text: { ...draft.text, ...blank } }, category),
			);
			setProblem(null);
			if (!writing.now().draft.text.title) return;
			writing.own = [...new Set<TextName>([...own, "title"])];
			const written = lineOf(writing.now().draft, "title");
			if (written) suggest(written);
		},
		/** What the Server has done already, whatever becomes of the rest of the form. */
		files: {
			stored: (id: string, storedId: string) => {
				const asStored = (files: Draft["files"]) =>
					files.map(({ file, ...each }) =>
						each.id === id ? { ...each, id: storedId } : { ...each, file },
					);
				const stored = writing
					.now()
					.draft.files.filter((each) => each.id === id);
				setStart((start) => ({
					...start,
					files: [...start.files, ...asStored(stored)],
				}));
				set((draft) => ({ ...draft, files: asStored(draft.files) }));
			},
			/** Everything but the files is saved, and the Item is in the Vault that somebody has chosen. */
			moved: () => {
				const { draft, start } = writing.now();
				const saved = {
					...draft,
					passkeys: draft.passkeys.filter(
						({ id }) => !draft.removed.includes(id),
					),
				};
				writing.set({
					draft: saved,
					start: { ...saved, files: start.files },
				});
			},
			removed: (id: string) => {
				const without = (now: Draft) => ({
					...now,
					files: now.files.filter((each) => each.id !== id),
				});
				setStart(without);
				set(without);
			},
		},
		changeOf: (finished: Draft): ItemChange => ({
			data:
				isNew || isContentChanged(finished, start, before)
					? itemDataOf(finished, before)
					: null,
			removedPasskeys: removedPasskeysOf(finished),
			files: fileChangesOf(finished, start),
			vaultId: finished.vaultId,
			savedIn: start.vaultId,
		}),
	};
}

/** What somebody has changed in an Item. */
export interface ItemChange {
	/** Nothing if only the files or the Vault of one that was there are others now. */
	data: DecryptedItemData | null;
	/** By their credential IDs. */
	removedPasskeys: string[];
	files: FileChanges;
	vaultId: string;
	/** Where this form has put the Item already. It is another Vault only while files of a move are missing. */
	savedIn: string;
}

/** Hears what the Server has done with the files, one by one. */
export type FileProgress = EntryForm["files"];

export type EntryForm = ReturnType<typeof useEntryForm>;

/** The lines that say something about other ones. */
function lineOf(
	{ category, text }: Draft,
	name: TextName,
): WrittenLine | undefined {
	switch (`${category} ${name}`) {
		case "login title":
			return { line: "loginTitle", text: text.title };
		case "login url":
			return { line: "website", text: text.url };
		case "credit-card cardNumber":
			return { line: "cardNumber", text: text.cardNumber };
		case "identity title":
			return { line: "identityTitle", text: text.title };
		case "identity firstName":
		case "identity lastName": {
			const { firstName, lastName } = text;
			return { line: "personName", firstName, lastName };
		}
	}
}

/** Besides the title, which stays in every kind. */
const GUESSED: readonly TextName[] = ["url", "firstName", "lastName"];

/** What Core said something about and nobody has written themselves. */
function guessOf(
	answer: Partial<ItemSuggestions>,
	own: readonly TextName[],
): Guess {
	const { title, website: url, firstName, lastName } = answer;
	const said = Object.entries({ title, url, firstName, lastName }).filter(
		([name, text]) => text != null && !own.includes(name as TextName),
	);
	return Object.fromEntries(said);
}

const EntryContext = createContext<EntryForm | null>(null);
export const EntryProvider = EntryContext.Provider;

/** The form that a line belongs to. */
export function useEntry(): EntryForm {
	const entry = useContext(EntryContext);
	if (!entry) throw new Error("A line needs an EntryForm around it.");
	return entry;
}
