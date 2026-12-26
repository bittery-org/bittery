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

/** Guessing how good a password is takes about a millisecond, so only a few are judged without a pause. */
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
	const judged = useJudgedPasswords(state === "ready" ? items : null);
	const report = useMemo(
		() =>
			state === "ready" && missing(items, judged).length <= AT_ONCE
				? reportPasswords(
						items,
						(password) => judged.get(password) ?? isWeakPassword(password),
					)
				: null,
		[items, state, judged],
	);
	return (
		<ReportContext.Provider value={report}>{children}</ReportContext.Provider>
	);
}

/** Whether each of these passwords is easy to guess. */
type Judged = ReadonlyMap<string, boolean>;

const missing = (items: readonly Item[], judged: Judged) =>
	[...passwordsOf(items)].filter((password) => !judged.has(password));

/** Judges a few more after each pause, and forgets those that nobody has any more. */
function useJudgedPasswords(items: readonly Item[] | null): Judged {
	const [judged, setJudged] = useState<Judged>(() => new Map());
	useEffect(() => {
		if (!items) return;
		const passwords = passwordsOf(items);
		const next = missing(items, judged).slice(0, AT_ONCE);
		if (next.length === 0 && judged.size === passwords.size) return;
		let isCurrent = true;
		void pause().then(() => {
			if (!isCurrent) return;
			const kept = [...judged].filter(([password]) => passwords.has(password));
			const added = next.map((it) => [it, isWeakPassword(it)] as const);
			setJudged(new Map([...kept, ...added]));
		});
		return () => {
			isCurrent = false;
		};
	}, [items, judged]);
	return judged;
}
