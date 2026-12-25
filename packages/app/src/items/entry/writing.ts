import type { PublicDecryptedItemData } from "@bittery/shared/types";
import {
	type Draft,
	hasLeftover,
	isChanged,
	newDraft,
	type Problem,
	type TextName,
} from "./draft";

interface Written {
	/** What the form began with, so that everybody knows what somebody has changed. */
	start: Draft;
	draft: Draft;
	/** The line that somebody has just added or brought back. It takes the focus. */
	fresh: string | null;
	problem: Problem | null;
	/** Nothing changes until the answer is there. */
	isSaving: boolean;
}

/**
 * What somebody writes about one Item. It belongs to the Item and not to the form: a list takes the row of
 * the form down and draws it again somewhere else, and then everything still stands there.
 */
export class Writing {
	/**
	 * What somebody has written themselves, or what was known from the beginning. Bittery does not change
	 * it any more.
	 */
	own: readonly TextName[];
	/** The last password that Bittery made for it. */
	made: string | undefined;
	/** Files that somebody had chosen before Bittery locked. Nobody but them can choose them again. */
	hasLostFiles = false;
	/** What Core has of it, so that nothing goes there twice. */
	kept: Draft | undefined;
	private written: Written;
	private readonly listeners = new Set<() => void>();

	constructor(
		start: Draft,
		/** The Item as it was. Nothing for a new one. */
		readonly before?: Partial<PublicDecryptedItemData>,
		known: readonly TextName[] = [],
	) {
		this.own = known;
		this.written = {
			start,
			draft: start,
			fresh: null,
			problem: null,
			isSaving: false,
		};
	}

	/** Something that somebody wrote for another kind has no place in this one. */
	get isMissingSome() {
		const { draft, start } = this.written;
		return this.before === undefined && hasLeftover(draft, start);
	}

	get isChanged() {
		const { draft, start } = this.written;
		return this.isMissingSome || isChanged(draft, start, this.before);
	}

	/** Everything but the files, which nobody can write down. */
	toText(): string {
		const { start, draft } = this.written;
		const files = draft.files.filter(({ file }) => !file);
		const isWithoutSome = files.length < draft.files.length;
		return JSON.stringify({
			before: this.before,
			own: this.own,
			made: this.made,
			hasLostFiles: this.hasLostFiles || isWithoutSome,
			start,
			draft: { ...draft, files },
		});
	}

	static fromText(text: string): Writing {
		const { before, own, made, hasLostFiles, start, draft } = JSON.parse(text);
		const writing = new Writing(start, before, own);
		writing.made = made;
		writing.hasLostFiles = hasLostFiles;
		writing.set({ draft });
		writing.kept = writing.now().draft;
		return writing;
	}

	/** For an Item that is not there any more: the same words as a new one. */
	asNew(vaultId: string): Writing {
		const { draft } = this.written;
		const writing = new Writing(newDraft(draft.category, vaultId), undefined);
		writing.own = this.own;
		writing.made = this.made;
		writing.hasLostFiles = this.hasLostFiles || draft.files.length > 0;
		// A passkey belongs to the Item that is gone.
		writing.set({ draft: { ...draft, vaultId, files: [], passkeys: [] } });
		return writing;
	}

	readonly now = () => this.written;

	readonly subscribe = (listener: () => void) => {
		this.listeners.add(listener);
		return () => {
			this.listeners.delete(listener);
		};
	};

	set(next: Partial<Written>) {
		this.written = { ...this.written, ...next };
		for (const listener of this.listeners) listener();
	}
}
