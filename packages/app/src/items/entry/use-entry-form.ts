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
} from "react";
import {
	type Draft,
	type FileChanges,
	fileChangesOf,
	hasLeftover,
	isChanged,
	isContentChanged,
	itemDataOf,
	type Problem,
	removedPasskeysOf,
	type TextName,
	withCategory,
	withCodeSetup,
} from "./draft";

interface FormStart {
	accountId: string;
	start: Draft;
	/** The Item as it was. Nothing for a new one, whose lines complete each other. */
	before?: Partial<PublicDecryptedItemData>;
	/** What is known from the beginning, so that no guess takes its place. */
	known?: readonly TextName[];
}

type Guess = Partial<Record<TextName, string>>;

/** What somebody writes about one Item, new or not. */
export function useEntryForm({
	accountId,
	start: first,
	before,
	known = [],
}: FormStart) {
	const runtime = useRuntimeClient();
	const [start, setStart] = useState(first);
	const [draft, setDraft] = useState(first);
	const [fresh, setFresh] = useState<string | null>(null);
	const [problem, setProblem] = useState<Problem | null>(null);
	const [usernames, setUsernames] = useState<readonly string[]>([]);
	/**
	 * What stands there right now, because Core answers between two renders. `own` is what somebody has
	 * written themselves. Bittery does not change it any more.
	 */
	const now = useRef({ draft: first, own: known });
	/** The last question to Core. The answer to an older one does not count any more. */
	const asked = useRef<Promise<unknown>>(undefined);
	/** What a website in the line for the name becomes once somebody goes on. */
	const onceDone = useRef<Guess | null>(null);
	/** The last password that Bittery made for this form. */
	const made = useRef<string>(undefined);
	const isNew = before === undefined;

	const set = (update: (draft: Draft) => Draft) => {
		now.current.draft = update(now.current.draft);
		setDraft(now.current.draft);
	};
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
				vaultId: now.current.draft.vaultId,
				written,
			}),
			(answer) => {
				const { own } = now.current;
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
		if (name === problem) setProblem(null);
		if (name === "title") onceDone.current = null;
		now.current.own = [
			...now.current.own.filter((each) => each !== name),
			...(value === "" ? [] : [name]),
		];
		write({ [name]: value });
		if (name === "totpSecret" && /^\s*otpauth:/i.test(value))
			return ask(runtime.readTotpLink(value), (setup) => {
				if (setup && now.current.draft.text.totpSecret === value)
					set((draft) => withCodeSetup(draft, setup));
			});
		const written = isNew && lineOf(now.current.draft, name);
		if (written) suggest(written);
	};
	/** Whatever becomes of the form, a password that somebody wanted to save can be found again. */
	const noteMade = ({ category, text }: Draft) => {
		if (category !== "login" || !text.password) return;
		if (text.password !== made.current) return;
		const { password, url: address } = text;
		runtime
			.noteMadePassword({ accountId, password, address, waitsFor: null })
			.catch(() => {});
	};
	const isMissingSome = isNew && hasLeftover(draft, start);

	return {
		accountId,
		draft,
		isNew,
		/** Something that somebody wrote for another kind has no place in this one. */
		isMissingSome,
		/** The addresses that somebody signs in with most. */
		usernames,
		/** The line that somebody has just added or brought back. It takes the focus. */
		fresh,
		problem,
		isChanged: isMissingSome || isChanged(draft, start, before),
		change: (
			update: (draft: Draft) => Draft,
			nowFresh: string | null = null,
		) => {
			set(update);
			setFresh(nowFresh);
		},
		write: writeLine,
		writeMade: (password: string) => {
			made.current = password;
			writeLine("password", password);
		},
		finishName,
		/** What to save, or nothing if a line is missing that Core cannot know about. */
		finish: async (): Promise<Draft | null> => {
			await finishName();
			const { draft } = now.current;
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
		start,
		/** Another kind of Item. What Bittery has filled in by itself goes, and it may do so again. */
		chooseKind: (category: ItemCategory) => {
			asked.current = undefined;
			onceDone.current = null;
			const { own } = now.current;
			const guessed = GUESSED.filter((name) => !own.includes(name));
			const blank = Object.fromEntries(guessed.map((name) => [name, ""]));
			setStart((start) => withCategory(start, category));
			set((draft) =>
				withCategory({ ...draft, text: { ...draft.text, ...blank } }, category),
			);
			setProblem(null);
			if (!now.current.draft.text.title) return;
			now.current.own = [...new Set<TextName>([...own, "title"])];
			const written = lineOf(now.current.draft, "title");
			if (written) suggest(written);
		},
		/** What the Server has done already, whatever becomes of the rest of the form. */
		files: {
			stored: (id: string, storedId: string) => {
				const asStored = (files: Draft["files"]) =>
					files.map(({ file, ...each }) =>
						each.id === id ? { ...each, id: storedId } : { ...each, file },
					);
				const stored = now.current.draft.files.filter((each) => each.id === id);
				setStart((start) => ({
					...start,
					files: [...start.files, ...asStored(stored)],
				}));
				set((draft) => ({ ...draft, files: asStored(draft.files) }));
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
