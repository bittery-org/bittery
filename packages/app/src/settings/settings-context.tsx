import type { EmergencyKit } from "@bittery/client-runtime/client";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import {
	createContext,
	type ReactNode,
	type RefObject,
	useContext,
	useEffect,
	useMemo,
	useRef,
	useState,
} from "react";
import { useLeaveCard } from "../frame/leaving";
import { useOpenCard } from "../frame/open-card";

export type SettingId =
	| "person"
	| "password"
	| "kit"
	| "words"
	| "devices"
	| "privateAccess"
	| "outside-links"
	| "import"
	| "backups"
	| "export"
	| "travel"
	| "delete";

/** A sheet that nobody has saved yet, and the master password that makes its new key count. */
export interface NewSheet {
	kit: EmergencyKit;
	masterPassword: string;
}

interface Settings {
	/** The one setting that is open as a card. */
	openId: string | null;
	open: (id: SettingId) => void;
	/** Asks first if something would be lost. */
	close: () => void;
	/** Everything is saved, so there is nothing to ask. */
	finish: () => void;
	/** What the open card shows, if that is not what it shows first. */
	view: string | undefined;
	turnTo: (view: string | undefined) => void;
	/** Opens the kit after a change that ended the old one. `null` if its new sheet could not be made. */
	openNewSheet: (sheet: NewSheet | null) => void;
	/** Until the card of the kit has taken it over. */
	newSheet: RefObject<NewSheet | null>;
}

const SettingsContext = createContext<Settings | null>(null);

export function useSettings(): Settings {
	const settings = useContext(SettingsContext);
	if (!settings) throw new Error("A setting needs the SettingsPage around it.");
	return settings;
}

export function SettingsProvider({ children }: { children: ReactNode }) {
	const { openId, open, close: finish } = useOpenCard("setting");
	const leaveCard = useLeaveCard();
	const newSheet = useRef<NewSheet | null>(null);
	const [shown, setShown] = useState<{ id: string | null; view?: string }>({
		id: openId,
	});
	const runtime = useRuntimeClient();
	// A key that nobody has saved is forgotten together with the card that showed it.
	useEffect(() => {
		if (openId !== "kit") return;
		return () => {
			void runtime.discardAccountSetup().catch(() => undefined);
		};
	}, [runtime, openId]);
	// Every card begins with what it shows first.
	if (shown.id !== openId) setShown({ id: openId });
	const settings = useMemo(
		(): Settings => ({
			openId,
			open: (id) => leaveCard(() => open(id)),
			close: () => leaveCard(finish),
			finish,
			view: shown.id === openId ? shown.view : undefined,
			turnTo: (view) => setShown({ id: openId, view }),
			openNewSheet: (sheet) => {
				newSheet.current = sheet;
				open("kit");
			},
			newSheet,
		}),
		[openId, open, finish, leaveCard, shown],
	);
	return (
		<SettingsContext.Provider value={settings}>
			{children}
		</SettingsContext.Provider>
	);
}
