import { useRuntimeSession } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, TipLayer } from "@bittery/ui";
import { useLocation, useParams } from "@tanstack/react-router";
import {
	type ReactNode,
	useCallback,
	useEffect,
	useMemo,
	useRef,
	useState,
} from "react";
import { ItemActionsProvider, useItemActions } from "../items/item-actions";
import { ItemsProvider, useItems } from "../items/items-provider";
import { useOpenItem } from "../items/open-item";
import { type ResultKeys, SearchResults } from "../search/search-results";
import { PasswordReportProvider } from "../security/password-reports";
import { SettingsColumn } from "../settings/settings-column";
import { InviteDialog } from "../team/invite-dialog";
import { useTeam } from "../team/use-team";
import { useArrivedVaults } from "../vaults/arrived-vaults";
import { GiveAccessProvider } from "../vaults/give-access";
import { NewVaultDialog } from "../vaults/new-vault-dialog";
import { VaultKeyTalkProvider } from "../vaults/vault-key-talk";
import { FrameContext } from "./frame-context";
import { Dock, Header } from "./header";
import { LeavingProvider, useBackStep, useLeave } from "./leaving";
import { isAside } from "./places";
import { type Query, SearchLine } from "./search-line";
import { Shelf } from "./shelf";
import { useCopyKeys } from "./use-copy-keys";
import { useKeyboardHeight } from "./use-keyboard-height";
import { VaultColumn } from "./vault-column";

interface AppFrameProps {
	/** What concerns the whole app and stands above every page. */
	notices?: ReactNode;
	children: ReactNode;
}

/** The frame around every page of the unlocked app: header, columns, search, and the bar of the phone. */
export function AppFrame(props: AppFrameProps) {
	const { accountId } = useRuntimeSession();
	return (
		// Another Account starts with nothing of the one before.
		<ItemsProvider key={accountId}>
			<LeavingProvider>
				<GiveAccessProvider>
					<VaultKeyTalkProvider>
						<ItemActionsProvider>
							<PasswordReportProvider>
								<Frame {...props} />
							</PasswordReportProvider>
						</ItemActionsProvider>
					</VaultKeyTalkProvider>
				</GiveAccessProvider>
			</LeavingProvider>
		</ItemsProvider>
	);
}

function Frame({ notices, children }: AppFrameProps) {
	const { m } = useI18n();
	const pathname = useLocation({ select: (location) => location.pathname });
	const { vaultId } = useParams({ strict: false }) as { vaultId?: string };
	const { vaultById } = useItems();
	const { openId, close } = useOpenItem();
	const [query, setQuery] = useQuery(pathname);
	const [isMakingVault, setIsMakingVault] = useState(false);
	const [isInviting, setIsInviting] = useState(false);
	const input = useRef<HTMLInputElement>(null);
	const page = useRef<HTMLElement>(null);
	const keys = useRef<ResultKeys | null>(null);
	const leave = useLeave();
	const { view } = useItemActions();
	useArrivedVaults();
	// Search, Team and the first page all need it, and it should be there when they open.
	useTeam();
	useScrolledMark();
	useKeyboardHeight();
	// In a form ⌘C copies what is marked, as everywhere else.
	useCopyKeys(view ? null : openId);
	useBackStep(query !== null && openId === null, () => setQuery(null));
	const toContent = () => page.current?.focus({ preventScroll: true });
	// biome-ignore lint/correctness/useExhaustiveDependencies: another page is there
	useEffect(() => {
		const { activeElement } = document;
		if (activeElement?.closest(".app-header nav, .app-dock")) toContent();
	}, [pathname]);

	const frame = useMemo(
		() => ({
			focusSearch: () => input.current?.focus(),
			newVault: () => setIsMakingVault(true),
			invite: () => setIsInviting(true),
		}),
		[],
	);
	const changeQuery = (next: Query) =>
		leave(() => {
			// The results take the place of the page, and of the card on it.
			if (openId !== null) close();
			setQuery(next);
			scrollTo({ top: 0, behavior: "instant" });
		});

	return (
		<FrameContext.Provider value={frame}>
			<div className="app-frame">
				<Button
					onClick={toContent}
					className="fixed top-2 left-2 z-tip not-focus-visible:sr-only"
				>
					{m.frame_to_content()}
				</Button>
				<Header />
				<SearchLine
					input={input}
					query={query}
					onChange={changeQuery}
					keys={keys}
					vaultName={vaultId && vaultById.get(vaultId)?.name}
					onDown={() =>
						page.current?.querySelector<HTMLElement>("[data-row-hit]")?.focus()
					}
				/>
				{pathname.startsWith("/settings") && query === null ? (
					<SettingsColumn />
				) : (
					<VaultColumn isSearching={query !== null && !vaultId} />
				)}
				<main ref={page} tabIndex={-1} className="app-page outline-none">
					{notices}
					{query === null ? (
						children
					) : (
						<SearchResults
							query={query}
							vaultId={vaultId}
							keys={keys}
							field={input}
							onLeave={() => setQuery(null)}
							onLeaveTop={frame.focusSearch}
						/>
					)}
				</main>
				{pathname.startsWith("/vaults") && !isAside(pathname) && <Shelf />}
				<Dock isHidden={query !== null && query !== ""} />
			</div>
			<NewVaultDialog open={isMakingVault} onOpenChange={setIsMakingVault} />
			<InviteDialog isOpen={isInviting} onChange={setIsInviting} />
			<TipLayer />
		</FrameContext.Provider>
	);
}

/** The search ends as soon as somebody goes to another page. */
function useQuery(pathname: string): [Query, (query: Query) => void] {
	const [search, setSearch] = useState<{ pathname: string; query: Query }>({
		pathname,
		query: null,
	});
	const setQuery = useCallback(
		(query: Query) => setSearch({ pathname, query }),
		[pathname],
	);
	return [search.pathname === pathname ? search.query : null, setQuery];
}

/** The ground behind the header only appears once something lies below it. */
function useScrolledMark() {
	useEffect(() => {
		const root = document.documentElement;
		const mark = () => root.toggleAttribute("data-scrolled", scrollY > 4);
		mark();
		addEventListener("scroll", mark, { passive: true });
		return () => {
			removeEventListener("scroll", mark);
			root.removeAttribute("data-scrolled");
		};
	}, []);
}
