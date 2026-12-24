import {
	createContext,
	type ReactNode,
	useContext,
	useEffect,
	useMemo,
	useState,
} from "react";
import { type Item, useItems } from "../items/items-provider";

interface WaitingPasswords {
	/** The new password for this Item, if somebody has taken it along to a website. */
	of: (item: Item) => string | undefined;
	keep: (item: Item, password: string) => void;
	forget: (item: Item) => void;
}

const WaitingContext = createContext<WaitingPasswords | null>(null);

export function useWaitingPasswords(): WaitingPasswords {
	const waiting = useContext(WaitingContext);
	if (!waiting) throw new Error("A page needs WaitingPasswordsProvider.");
	return waiting;
}

/**
 * New passwords that a website may have already and Bittery has not. Whoever closes the card in between
 * finds them again, and nobody closes the window without a warning. They end with the unlocked app.
 */
export function WaitingPasswordsProvider({
	children,
}: {
	children: ReactNode;
}) {
	const { items } = useItems();
	/** With the password they take the place of: once that is gone, nothing waits any more. */
	const [kept, setKept] = useState<
		ReadonlyMap<string, { password: string; instead: string | undefined }>
	>(new Map());
	const waiting = useMemo((): WaitingPasswords => {
		const change = (id: string, entry?: { password: string; item: Item }) =>
			setKept((now) => {
				const next = new Map(now);
				if (entry)
					next.set(id, {
						password: entry.password,
						instead: entry.item.password,
					});
				else next.delete(id);
				return next;
			});
		return {
			of: ({ id, password }) => {
				const entry = kept.get(id);
				return entry?.instead === password ? entry?.password : undefined;
			},
			keep: (item, password) => change(item.id, { item, password }),
			forget: ({ id }) => change(id),
		};
	}, [kept]);
	const isAnyWaiting = kept.size > 0 && items.some((item) => waiting.of(item));
	useEffect(() => {
		if (!isAnyWaiting) return;
		const warn = (event: BeforeUnloadEvent) => event.preventDefault();
		addEventListener("beforeunload", warn);
		return () => removeEventListener("beforeunload", warn);
	}, [isAnyWaiting]);
	return (
		<WaitingContext.Provider value={waiting}>
			{children}
		</WaitingContext.Provider>
	);
}
