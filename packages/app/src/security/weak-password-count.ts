import { isWeakPassword } from "@bittery/shared/password-analysis";
import { useEffect, useState } from "react";
import { useItems } from "../items/items-provider";

/** Guessing how good a password is takes about a millisecond, so there is a pause after a few. */
const AT_ONCE = 12;

const pause = () =>
	new Promise<void>((resolve) => {
		if (typeof requestIdleCallback === "function")
			requestIdleCallback(() => resolve(), { timeout: 1000 });
		else setTimeout(resolve, 16);
	});

/**
 * How many passwords really have to be changed. Several Items with the same one count once less than
 * they are, because the last of them may keep it.
 */
export function useWeakPasswordCount(): number {
	const { items } = useItems();
	const [count, setCount] = useState(0);
	// It goes with the unlocked app, so that no password stays behind in memory.
	const [known] = useState(() => new Map<string, boolean>());
	useEffect(() => {
		let isCurrent = true;
		const uses = new Map<string, number>();
		for (const { category, password } of items)
			if (category === "login" && password)
				uses.set(password, (uses.get(password) ?? 0) + 1);
		void (async () => {
			let toDo = 0;
			let looked = 0;
			for (const [password, times] of uses) {
				if (!known.has(password)) {
					if (looked++ % AT_ONCE === 0) await pause();
					if (!isCurrent) return;
					known.set(password, isWeakPassword(password));
				}
				toDo += known.get(password) ? times : times - 1;
			}
			setCount(toDo);
		})();
		return () => {
			isCurrent = false;
		};
	}, [items, known]);
	return count;
}
