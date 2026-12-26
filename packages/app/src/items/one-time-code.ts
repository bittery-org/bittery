import { useRuntimeClient } from "@bittery/client-runtime/react";
import { generateTotpAt } from "@bittery/shared/totp";
import type { SharedItemPayload } from "@bittery/shared/types";
import {
	useEffect,
	useEffectEvent,
	useState,
	useSyncExternalStore,
} from "react";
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

/** In two halves that are easier to read. `null` if its key is damaged, `undefined` until it is there. */
type RunningCode = [string, string] | null | undefined;

export function useOneTimeCode(item: Item): RunningCode {
	const runtime = useRuntimeClient();
	const { accountId, id: itemId, totpPeriod, projection } = item;
	return useRunningCode(
		() => runtime.itemTotp({ accountId, itemId }),
		// Another key makes other codes at once.
		`${itemId}:${projection.updatedAt}`,
		totpPeriod,
	);
}

/**
 * The Item with the key of its codes, for the form and for the preview of a link. The list never has it.
 * Nothing until Core has answered.
 */
export function useWithCodeKey(item: Item): Item | null {
	const runtime = useRuntimeClient();
	const [key, setKey] = useState<string | null>(null);
	const { accountId, id: itemId, hasTotp } = item;
	useEffect(() => {
		if (!hasTotp) return;
		let isShown = true;
		runtime.itemTotpKey({ accountId, itemId }).then(
			(key) => isShown && setKey(key),
			// A form works without it. Core keeps the key that nobody has touched.
			() => isShown && setKey(""),
		);
		return () => {
			isShown = false;
		};
	}, [runtime, accountId, itemId, hasTotp]);
	if (hasTotp && key === null) return null;
	return key ? { ...item, totpSecret: key } : item;
}

/** The code of an Item that somebody has shared. Whoever opens a link has no Core, only the key. */
export function useSharedCode(item: SharedItemPayload): RunningCode {
	const key = {
		secret: item.totpSecret ?? "",
		algorithm: item.totpAlgorithm,
		digits: item.totpDigits,
		period: item.totpPeriod,
	};
	return useRunningCode(
		() => generateTotpAt(key, nowInSeconds()),
		JSON.stringify(key),
		item.totpPeriod,
	);
}

function useRunningCode(
	make: () => Promise<string>,
	of: string,
	period = 30,
): RunningCode {
	const turn = useSyncExternalStore(
		subscribe,
		() => Math.floor(nowInSeconds() / period),
		() => 0,
	);
	const [code, setCode] = useState<string | null>();
	const makeNow = useEffectEvent(make);
	// biome-ignore lint/correctness/useExhaustiveDependencies: each turn of the clock has a new code
	useEffect(() => {
		let isShown = true;
		makeNow().then(
			(made) => isShown && setCode(made),
			() => isShown && setCode(null),
		);
		return () => {
			isShown = false;
		};
	}, [of, turn]);
	if (!code) return code === undefined ? undefined : null;
	const half = Math.ceil(code.length / 2);
	return [code.slice(0, half), code.slice(half)];
}
