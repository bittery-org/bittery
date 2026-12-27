import { errorText } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { copyText } from "@bittery/ui";
import { useSyncExternalStore } from "react";
import { useToast } from "../frame/messages";
import type { Item } from "./items-provider";
import { noteItemUsed } from "./note-use";
import { type Step, type StepName, stepLabel, stepsOf } from "./steps";

/** Whoever has copied one step often wants the next one. It is a little brighter for this long. */
const NEXT_STEP_MS = 180_000;

export interface LastCopied {
	accountId: string;
	itemId: string;
	/** The step that probably comes next. */
	next: StepName | null;
}

let last: LastCopied | null = null;
let tellHost: ((copied: LastCopied) => void) | null = null;
let forgetting: ReturnType<typeof setTimeout> | undefined;
const listeners = new Set<() => void>();

/** Also for a window that was closed meanwhile, and goes on where somebody was. */
export function goOnAfter(copied: LastCopied | null) {
	last = copied;
	clearTimeout(forgetting);
	if (last) forgetting = setTimeout(() => goOnAfter(null), NEXT_STEP_MS);
	for (const listener of listeners) listener();
}

export const lastCopied = () => last;

/** For a host whose window closes as soon as somebody goes on. */
export function whenCopied(tell: (copied: LastCopied) => void) {
	tellHost = tell;
}

const subscribe = (listener: () => void) => {
	listeners.add(listener);
	return () => {
		listeners.delete(listener);
	};
};

/** For this Item, after somebody has copied the step before. */
export function useNextStep(itemId: string): StepName | null {
	return useSyncExternalStore(
		subscribe,
		() => (last?.itemId === itemId ? last.next : null),
		() => null,
	);
}

/** One place for each step of an Item. A list, a card and the right column show the same copy. */
export const placeOf = (item: Item, name: string) => `${item.id}:${name}`;

/** Copies a step, or any other value of an Item, and says so. */
export function useCopy() {
	const { m } = useI18n();
	const toast = useToast();
	const runtime = useRuntimeClient();

	const copyValue = async (
		item: Item,
		text: string,
		label: string,
		place: string,
		isSecret: boolean,
	): Promise<boolean> => {
		try {
			await copyText(text, {
				place,
				isSecret,
				announcement: isSecret
					? m.item_copied_secret({ label })
					: m.item_copied({ label }),
			});
			noteItemUsed(runtime, item);
			return true;
		} catch {
			toast.error(m.copy_failed());
			return false;
		}
	};

	const copyStep = async (
		item: Item,
		step: Step,
		place = placeOf(item, step.name),
	) => {
		try {
			const { accountId, id: itemId } = item;
			const text =
				step.value ??
				(step.name === "code"
					? await runtime.itemTotp({ accountId, itemId })
					: await runtime.readItemValue({
							accountId,
							itemId,
							step: step.name,
						}));
			const isCopied = await copyValue(
				item,
				text,
				stepLabel(step.name),
				place,
				step.isSecret,
			);
			if (!isCopied) return;
			const steps = stepsOf(item);
			const following =
				steps[steps.findIndex(({ name }) => name === step.name) + 1];
			const copied = { accountId, itemId, next: following?.name ?? null };
			goOnAfter(copied);
			tellHost?.(copied);
		} catch (error) {
			toast.error(errorText(error));
		}
	};

	return { copyValue, copyStep };
}
