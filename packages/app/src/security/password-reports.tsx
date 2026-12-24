import { isWeakPassword } from "@bittery/shared/password-analysis";
import {
	createContext,
	type ReactNode,
	useContext,
	useEffect,
	useMemo,
	useState,
} from "react";
import { type Item, useItems } from "../items/items-provider";
import {
	type PasswordReport,
	passwordsOf,
	reportPasswords,
} from "./password-report";

/** Guessing how good a password is takes about a millisecond, so there is a pause after a few. */
const AT_ONCE = 12;

const pause = () =>
	new Promise<void>((resolve) => {
		if (typeof requestIdleCallback === "function")
			requestIdleCallback(() => resolve(), { timeout: 1000 });
		else setTimeout(resolve, 16);
	});

const ReportContext = createContext<PasswordReport | null>(null);

/** What is to do about the passwords, or nothing as long as Bittery still looks at them. */
export const usePasswordReport = () => useContext(ReportContext);

/** The group in which this Item has something to do, if there is one. */
export const useGroupOf = (item: Item) =>
	usePasswordReport()?.groups.find(({ items }) =>
		items.some(({ id }) => id === item.id),
	);

/**
 * Looks at every password once, for the number in the header and for the page. It goes with the
 * unlocked app, so that no password stays behind in memory.
 */
export function PasswordReportProvider({ children }: { children: ReactNode }) {
	const { items, state } = useItems();
	const isWeak = useWeakPasswords(state === "ready" ? items : null);
	const report = useMemo(
		() =>
			isWeak &&
			reportPasswords(items, (password) => isWeak.get(password) ?? false),
		[items, isWeak],
	);
	return (
		<ReportContext.Provider value={report}>{children}</ReportContext.Provider>
	);
}

/** Which passwords are easy to guess. A new one is judged a moment later. */
function useWeakPasswords(
	items: readonly Item[] | null,
): ReadonlyMap<string, boolean> | null {
	const [known, setKnown] = useState<ReadonlyMap<string, boolean> | null>(null);
	useEffect(() => {
		if (!items) return;
		const passwords = passwordsOf(items);
		if (
			known?.size === passwords.size &&
			[...passwords].every((password) => known.has(password))
		)
			return;
		let isCurrent = true;
		void (async () => {
			const next = new Map<string, boolean>();
			let looked = 0;
			for (const password of passwords) {
				let isWeak = known?.get(password);
				if (isWeak === undefined) {
					if (looked++ % AT_ONCE === 0) await pause();
					if (!isCurrent) return;
					isWeak = isWeakPassword(password);
				}
				next.set(password, isWeak);
			}
			if (isCurrent) setKnown(next);
		})();
		return () => {
			isCurrent = false;
		};
	}, [items, known]);
	return known;
}
