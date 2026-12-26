import {
	createContext,
	type ReactNode,
	useContext,
	useEffect,
	useRef,
	useState,
} from "react";
import { type Item, useItems } from "../items/items-provider";
import { loadPasswordRating } from "./password-rating";
import {
	type PasswordReport,
	passwordsOf,
	reportPasswords,
} from "./password-report";

/** Most passwords are judged in less than a millisecond, a long one in up to forty. After so long there is a pause. */
const MOST_MS = 8;
/** So few new ones leave the report as it was until they are judged as well. */
const FEW = 12;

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
	const isReady = state === "ready";
	const [report, setReport] = useState<PasswordReport | null>(null);
	/** Whether each password is easy to guess, as far as Bittery has looked. */
	const isWeak = useRef(new Map<string, boolean>());
	useEffect(() => {
		if (!isReady) return;
		const judged = isWeak.current;
		const passwords = passwordsOf(items);
		const missing = [...passwords].filter((it) => !judged.has(it));
		if (missing.length > FEW) setReport(null);
		let isCurrent = true;
		const look = async () => {
			let restedAt = Number.NEGATIVE_INFINITY;
			for (const password of missing) {
				const { isWeakPassword } = await loadPasswordRating();
				if (performance.now() - restedAt >= MOST_MS) {
					await pause();
					restedAt = performance.now();
				}
				if (!isCurrent) return;
				judged.set(password, isWeakPassword(password));
			}
			for (const password of judged.keys())
				if (!passwords.has(password)) judged.delete(password);
			setReport(reportPasswords(items, (it) => judged.get(it) ?? false));
		};
		// If the rating does not come, nothing is said about the passwords.
		look().catch(() => {});
		return () => {
			isCurrent = false;
		};
	}, [items, isReady]);
	return (
		<ReportContext.Provider value={isReady ? report : null}>
			{children}
		</ReportContext.Provider>
	);
}
