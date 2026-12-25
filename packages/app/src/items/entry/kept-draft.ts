import type { FormDraft } from "@bittery/client-runtime/client";
import {
	canWriteVault,
	creatableVaults,
} from "@bittery/client-runtime/presentation";
import type { DraftPlace } from "@bittery/client-runtime/protocol";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useEffect, useEffectEvent } from "react";
import { type Item, useItems } from "../items-provider";
import { Writing } from "./writing";

/**
 * Hands Core what somebody writes, once they have paused for this long, so that a Lock takes nothing away.
 * Without a pause it is every change at once. `item` is the one as it was when the form opened, and
 * nothing for a new one.
 */
export function useKeptOverLock(
	writing: Writing,
	accountId: string,
	item: Item | null | undefined,
	pauseMs: number,
) {
	const runtime = useRuntimeClient();
	useEffect(() => {
		if (item === undefined) return;
		// It only helps. The form works without it.
		const failed = () => {};
		let pause: ReturnType<typeof setTimeout> | undefined;
		const keep = () => {
			const { draft, isSaving } = writing.now();
			if (isSaving) return;
			writing.kept = draft;
			runtime
				.keepDraft({
					accountId,
					place: placeOf(item, draft.category),
					vaultId: draft.vaultId,
					content: JSON.stringify({ item, writing: writing.toText() }),
				})
				.catch(failed);
		};
		const follow = () => {
			clearTimeout(pause);
			if (!writing.isChanged) {
				if (!writing.kept) return;
				// Nobody is asked before a form like this closes.
				writing.kept = undefined;
				runtime.dropDraft(accountId).catch(failed);
			} else if (writing.kept !== writing.now().draft) {
				if (pauseMs > 0) pause = setTimeout(keep, pauseMs);
				else keep();
			}
		};
		follow();
		const release = writing.subscribe(follow);
		return () => {
			release();
			clearTimeout(pause);
		};
	}, [runtime, writing, accountId, item, pauseMs]);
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

/**
 * Opens the form again that somebody was writing in, once its Account is open and its Items are here. If
 * its Item is gone, or somebody else decides about it by now, the same words begin a new one.
 */
export function useKeptForm({
	isBusy,
	newVaultId,
	onEdit,
	onNew,
}: {
	/** Something else is open already. */
	isBusy: boolean;
	/** For a new Item whose Vault takes nothing any more. */
	newVaultId: string | undefined;
	onEdit: (item: Item, writing: Writing) => void;
	onNew: (writing: Writing) => void;
}) {
	const runtime = useRuntimeClient();
	const { accountId, items, state, vaults } = useItems();
	const goOn = useEffectEvent(({ place, vaultId, content }: FormDraft) => {
		if (isBusy) return;
		const { item, writing } = readKept(content);
		const now =
			place.type === "item" && items.find(({ id }) => id === place.itemId);
		if (item && now && !now.unsaved && canWriteVault(vaults, now.vaultId))
			return onEdit(item, writing);
		const isThere = creatableVaults(vaults).some(({ id }) => id === vaultId);
		const target = isThere ? vaultId : (newVaultId ?? "");
		onNew(item ? writing.asNew(target) : writing);
	});
	const isReady = state === "ready";
	useEffect(() => {
		if (!isReady || accountId === null) return;
		let isHere = true;
		runtime.readDraft(accountId).then(
			(draft) => draft && isHere && goOn(draft),
			() => {},
		);
		return () => {
			isHere = false;
		};
	}, [runtime, accountId, isReady]);
}

/** The form as it was. */
function readKept(content: string): {
	item: Item | null;
	writing: Writing;
} {
	const { item, writing } = JSON.parse(content);
	return { item, writing: Writing.fromText(writing) };
}
