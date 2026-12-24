import { generateTotp } from "@bittery/shared/totp";
import { useEffect, useState, useSyncExternalStore } from "react";
import { codeOptions } from "./copying";
import type { Item } from "./items-provider";

const listeners = new Set<() => void>();
let clock: ReturnType<typeof setInterval> | undefined;

/** One clock for every code on the page. */
function subscribe(listener: () => void) {
	listeners.add(listener);
	clock ??= setInterval(() => {
		for (const each of listeners) each();
	}, 1000);
	return () => {
		listeners.delete(listener);
		if (listeners.size === 0) {
			clearInterval(clock);
			clock = undefined;
		}
	};
}

const nowInSeconds = () => Math.floor(Date.now() / 1000);

export function useSecondsLeft(period = 30): number {
	return useSyncExternalStore(
		subscribe,
		() => period - (nowInSeconds() % period),
		() => period,
	);
}

/** The code of an Item, in two halves that are easier to read. Nothing if its key is damaged. */
export function useOneTimeCode(item: Item): [string, string] | null {
	const { secret, algorithm, digits, period = 30 } = codeOptions(item);
	const turn = useSyncExternalStore(
		subscribe,
		() => Math.floor(nowInSeconds() / period),
		() => 0,
	);
	const [code, setCode] = useState<string | null>(null);
	// biome-ignore lint/correctness/useExhaustiveDependencies: each turn of the clock has a new code
	useEffect(() => {
		let isShown = true;
		generateTotp({ secret, algorithm, digits, period }).then(
			(result) => isShown && setCode(result.code),
			() => isShown && setCode(null),
		);
		return () => {
			isShown = false;
		};
	}, [secret, algorithm, digits, period, turn]);
	if (code === null) return null;
	const half = Math.ceil(code.length / 2);
	return [code.slice(0, half), code.slice(half)];
}
