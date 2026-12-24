import { RuntimeRequestError } from "@bittery/client-runtime/client";
import {
	errorText,
	isCancelled,
	isConnectionRequired,
} from "@bittery/client-runtime/presentation";
import type { CreateShareDraft } from "@bittery/client-runtime/protocol";
import {
	useAccountPresentationState,
	useRuntimeClient,
	useRuntimeMutation,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import {
	createContext,
	type ReactNode,
	useContext,
	useEffect,
	useRef,
} from "react";
import { useItemActions } from "../items/item-actions";
import { type Item, useItems } from "../items/items-provider";
import { useOpenItem } from "../items/open-item";

/** What somebody chose for a link, and the link. Nothing else in Bittery knows it. */
export interface CreatedLink {
	itemId: string;
	url: string;
	terms: CreateShareDraft;
	endsAt: Date;
	isCopied: boolean;
}

interface CreatedLinks {
	linkOf: (item: Item) => CreatedLink | null;
	/** Answers with the reason if there is no link. */
	create: (item: Item, terms: CreateShareDraft) => Promise<string | null>;
	markCopied: () => void;
}

const LinksContext = createContext<CreatedLinks | null>(null);

export function useCreatedLinks(): CreatedLinks {
	const links = useContext(LinksContext);
	if (!links) throw new Error("Sharing needs a CreatedLinkProvider above it.");
	return links;
}

/**
 * Holds a link from the moment it exists until somebody has seen it and left. One that arrives after
 * they went elsewhere waits until they share this Item again.
 */
export function CreatedLinkProvider({ children }: { children: ReactNode }) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const { accountId } = useItems();
	const { view } = useItemActions();
	const { openId } = useOpenItem();
	const [link, setLink] = useAccountPresentationState<CreatedLink>(accountId);
	const createShare = useRuntimeMutation({
		accountId: () => accountId,
		mutationFn: (
			{ item, draft }: { item: Item; draft: CreateShareDraft },
			signal,
		) =>
			runtime.createShare(
				{ accountId: item.accountId, itemId: item.id, draft },
				{ signal },
			),
	});

	const isShown = view === "share" && link !== null && link.itemId === openId;
	const wasShown = useRef(false);
	// biome-ignore lint/correctness/useExhaustiveDependencies: only when the link goes out of sight
	useEffect(() => {
		if (wasShown.current && !isShown) setLink(null);
		wasShown.current = isShown;
	}, [isShown]);

	const links: CreatedLinks = {
		linkOf: (item) => (link?.itemId === item.id ? link : null),
		create: async (item, terms) => {
			try {
				const answer = await createShare.mutateAsync({ item, draft: terms });
				if (answer.type !== "shareLinkCreated")
					return answer.reason === "readOnly"
						? m.error_read_only()
						: m.error_gone();
				setLink({
					itemId: item.id,
					url: answer.link.shareUrl,
					terms,
					endsAt: new Date(answer.link.expiresAt),
					isCopied: false,
				});
				return null;
			} catch (error) {
				if (isCancelled(error)) return null;
				if (
					error instanceof RuntimeRequestError &&
					error.code === "NOT_APPLIED"
				)
					return m.share_change_refused();
				// The Server may have made a link that nobody has now.
				return isConnectionRequired(error)
					? m.share_needs_server()
					: errorText(error);
			}
		},
		markCopied: () => link && setLink({ ...link, isCopied: true }),
	};
	return (
		<LinksContext.Provider value={links}>{children}</LinksContext.Provider>
	);
}
