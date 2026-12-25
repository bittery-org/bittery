import type { PublicDecryptedItemData } from "@bittery/shared/types";
import {
	type Draft,
	hasLeftover,
	isChanged,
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
