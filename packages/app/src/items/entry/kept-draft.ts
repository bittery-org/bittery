import type { DraftPlace } from "@bittery/client-runtime/protocol";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useEffect } from "react";
import type { Item } from "../items-provider";
import { Writing } from "./writing";

const PAUSE_MS = 1_000;

/**
 * Hands Core what somebody writes, a moment after they have paused, so that a Lock takes nothing away.
 * `item` is the one as it was when the form opened, and nothing for a new one.
 */
export function useKeptOverLock(
	writing: Writing,
	accountId: string,
	item: Item | null | undefined,
) {
	const runtime = useRuntimeClient();
	useEffect(() => {
		if (item === undefined) return;
		// It only helps. The form works without it.
		const failed = () => {};
		let isKept = writing.isChanged;
		let pause: ReturnType<typeof setTimeout> | undefined;
		const keep = () => {
			const { draft, isSaving } = writing.now();
			if (isSaving) return;
			isKept = true;
			runtime
				.keepDraft({
					accountId,
					place: placeOf(item, draft.category),
					vaultId: draft.vaultId,
					content: JSON.stringify({ item, writing: writing.toText() }),
				})
				.catch(failed);
		};
		const keepSoon = () => {
			clearTimeout(pause);
			if (writing.isChanged) pause = setTimeout(keep, PAUSE_MS);
			else if (isKept) {
				// Nobody is asked before a form like this closes.
				isKept = false;
				runtime.dropDraft(accountId).catch(failed);
			}
		};
		if (writing.isChanged) keepSoon();
		const release = writing.subscribe(keepSoon);
		return () => {
			release();
			clearTimeout(pause);
		};
	}, [runtime, writing, accountId, item]);
}

/** For somebody who has given up what they wrote, or saved it. */
export function useDropDraft(accountId: string | null) {
	const runtime = useRuntimeClient();
	return () => {
		if (accountId !== null) runtime.dropDraft(accountId).catch(() => {});
	};
}

const placeOf = (item: Item | null, category: Item["category"]): DraftPlace =>
	item
		? { type: "item", itemId: item.id }
		: {
				type: "new",
				category: category === "totp" ? "authenticator" : category,
			};

/** The form as it was. */
export function readKept(content: string): {
	item: Item | null;
	writing: Writing;
} {
	const { item, writing } = JSON.parse(content);
	return { item, writing: Writing.fromText(writing) };
}
