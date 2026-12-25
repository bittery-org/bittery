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
		let isKept = false;
		let pause: ReturnType<typeof setTimeout> | undefined;
		const keep = () => {
			const { draft, isSaving } = writing.now();
			if (isSaving) return;
			// It only helps. The form works without it.
			const failed = () => {};
			if (writing.isChanged)
				runtime
					.keepDraft({
						accountId,
						place: placeOf(item, draft.category),
						vaultId: draft.vaultId,
						content: JSON.stringify({ item, writing: writing.toText() }),
					})
					.catch(failed);
			else if (isKept) runtime.dropDraft(accountId).catch(failed);
			isKept = writing.isChanged;
		};
		const keepSoon = () => {
			clearTimeout(pause);
			pause = setTimeout(keep, PAUSE_MS);
		};
		if (writing.isChanged) keepSoon();
		const release = writing.subscribe(keepSoon);
		return () => {
			release();
			clearTimeout(pause);
		};
	}, [runtime, writing, accountId, item]);
}

const placeOf = (item: Item | null, category: Item["category"]): DraftPlace =>
	item
		? { type: "item", itemId: item.id }
		: {
				type: "new",
				category: category === "totp" ? "authenticator" : category,
			};

/** The form as it was, or nothing if an older app has kept it in another way. */
export function readKept(
	content: string,
): { item: Item | null; writing: Writing } | null {
	try {
		const { item, writing } = JSON.parse(content);
		return { item, writing: Writing.fromText(writing) };
	} catch {
		return null;
	}
}
