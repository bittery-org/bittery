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
import { useLoss } from "../frame/leaving";
import { useItemActions } from "../items/item-actions";
import { type Item, useItems } from "../items/items-provider";
import { useOpenItem } from "../items/open-item";
import type { Duration } from "./share-moment";

/** What somebody chose for all links that are made at once. */
export type ShareTerms = Omit<CreateShareDraft, "accessMode" | "allowedEmail">;

/** What somebody has chosen and written so far, before there is a link. */
export interface ShareDraft {
	who: "anyone" | "people";
	addresses: readonly string[];
	/** An address that is not at its end yet, or is none. */
	text: string;
	/** What is wrong with it. */
	textProblem?: string;
	duration: Duration;
	isOnce: boolean;
	isNamed: boolean;
	hasCode: boolean;
	isCreating: boolean;
	/** Why there is no link. */
	problem: string | null;
}

/** An Item that is nothing but a code has nothing else to share. */
export const isOnlyCode = ({ category }: Item) => category === "totp";

const newDraft = (item: Item): ShareDraft => ({
	who: "anyone",
	addresses: [],
	text: "",
	duration: "7days",
	isOnce: false,
	isNamed: true,
	hasCode: isOnlyCode(item),
	isCreating: false,
	problem: null,
});

/** One link for one person, or one for anybody who has it. Nothing else in Bittery knows it. */
export interface CreatedLink {
	/** Whom it is for, or nothing if anybody may open it. */
	email: string | null;
	/** Only there once the Server has it. */
	made?: { url: string; endsAt: Date };
	/** Why there is none. */
	problem?: string;
	isCopied: boolean;
}

export interface CreatedShare {
	itemId: string;
	terms: ShareTerms;
	links: readonly CreatedLink[];
}

interface CreatedLinks {
	/** The form for this Item. It outlives its row, which a list may draw anew at any time. */
	draftOf: (item: Item) => ShareDraft;
	changeDraft: (
		item: Item,
		update: (now: ShareDraft) => Partial<ShareDraft>,
	) => void;
	shareOf: (item: Item) => CreatedShare | null;
	/**
	 * Makes one link for each address, or a single one for anybody. Answers with the reason if there is
	 * not even one.
	 */
	create: (
		item: Item,
		terms: ShareTerms,
		emails: readonly string[] | null,
	) => Promise<string | null>;
	/** Tries the one that did not work again. */
	retry: (item: Item, email: string) => Promise<void>;
	markCopied: (emails: readonly (string | null)[]) => void;
}

const LinksContext = createContext<CreatedLinks | null>(null);

export function useCreatedLinks(): CreatedLinks {
	const links = useContext(LinksContext);
	if (!links) throw new Error("Sharing needs a CreatedLinkProvider above it.");
	return links;
}

/** `isFinal` means that the others would fail for the same reason. */
type Attempt = Pick<CreatedLink, "made" | "problem"> & { isFinal?: boolean };

/**
 * Holds links from the moment they exist until somebody has seen them and left. Those that arrive after
 * they went elsewhere wait until they share this Item again.
 */
export function CreatedLinkProvider({ children }: { children: ReactNode }) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const { accountId } = useItems();
	const { view } = useItemActions();
	const { openId } = useOpenItem();
	const [share, setShare, readShare] =
		useAccountPresentationState<CreatedShare>(accountId);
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

	const [written, setWritten, readWritten] = useAccountPresentationState<{
		itemId: string;
		draft: ShareDraft;
	}>(accountId);
	const formId = view === "share" ? openId : null;
	// biome-ignore lint/correctness/useExhaustiveDependencies: only when somebody leaves the form
	useEffect(() => () => setWritten(null), [formId]);

	// Asked here and not in the form, because its row may be gone. Links that are made ask for themselves.
	useLoss(() => {
		const { itemId, draft } = written ?? {};
		const hasAddress =
			draft && (draft.addresses.length > 0 || draft.text.trim() !== "");
		return hasAddress && itemId === formId && itemId !== share?.itemId
			? {
					title: m.share_form_leave_title(),
					text: m.share_form_leave_text(),
					leave: m.form_leave(),
					stay: m.form_stay(),
				}
			: null;
	});

	const isShown = view === "share" && share !== null && share.itemId === openId;
	const wasShown = useRef(false);
	// biome-ignore lint/correctness/useExhaustiveDependencies: only when the links go out of sight
	useEffect(() => {
		if (wasShown.current && !isShown) setShare(null);
		wasShown.current = isShown;
	}, [isShown]);

	/** Throws only if the Account is gone, and then there is nobody to tell. */
	const attempt = async (
		item: Item,
		terms: ShareTerms,
		email: string | null,
	): Promise<Attempt> => {
		try {
			const answer = await createShare.mutateAsync({
				item,
				draft: {
					...terms,
					accessMode: email === null ? "anyone" : "email-restricted",
					allowedEmail: email ?? undefined,
				},
			});
			if (answer.type !== "shareLinkCreated")
				return {
					problem:
						answer.reason === "readOnly" ? m.error_read_only() : m.error_gone(),
					isFinal: true,
				};
			const { shareUrl, expiresAt } = answer.link;
			return { made: { url: shareUrl, endsAt: new Date(expiresAt) } };
		} catch (error) {
			if (isCancelled(error)) throw error;
			const code = error instanceof RuntimeRequestError ? error.code : null;
			if (code === "NOT_APPLIED")
				return { problem: m.share_change_refused(), isFinal: true };
			// Core has asked three times by then. The Server may have made a link that nobody has now.
			if (code === "OUTCOME_UNKNOWN" || isConnectionRequired(error))
				return { problem: m.share_needs_server(), isFinal: true };
			return { problem: errorText(error), isFinal: code === "RATE_LIMITED" };
		}
	};
	const change = (
		itemId: string,
		emails: readonly (string | null)[],
		part: Partial<CreatedLink>,
	) => {
		const now = readShare();
		if (now?.itemId !== itemId) return;
		setShare({
			...now,
			links: now.links.map((link) =>
				emails.includes(link.email) ? { ...link, ...part } : link,
			),
		});
	};

	const links: CreatedLinks = {
		draftOf: (item) =>
			written?.itemId === item.id ? written.draft : newDraft(item),
		changeDraft: (item, update) => {
			const now = readWritten();
			const draft = now?.itemId === item.id ? now.draft : newDraft(item);
			setWritten({ itemId: item.id, draft: { ...draft, ...update(draft) } });
		},
		shareOf: (item) => (share?.itemId === item.id ? share : null),
		create: async (item, terms, emails) => {
			const all = (emails ?? [null]).map(
				(email): CreatedLink => ({ email, isCopied: false }),
			);
			let stop: string | undefined;
			try {
				for (const [index, link] of all.entries()) {
					const { isFinal, ...result }: Attempt = stop
						? { problem: stop }
						: await attempt(item, terms, link.email);
					if (isFinal) stop = result.problem;
					all[index] = { ...link, ...result };
					// From the first one on they are in sight, and the others follow one by one.
					if (!all.some(({ made }) => made)) continue;
					if (readShare()?.itemId === item.id)
						change(item.id, [link.email], result);
					else setShare({ itemId: item.id, terms, links: [...all] });
				}
			} catch {
				return null;
			}
			return all.some(({ made }) => made) ? null : (all[0]?.problem ?? null);
		},
		retry: async (item, email) => {
			if (!share) return;
			change(item.id, [email], { problem: undefined });
			try {
				const { isFinal: _, ...result } = await attempt(
					item,
					share.terms,
					email,
				);
				change(item.id, [email], result);
			} catch {
				// The Account is gone, and the links with it.
			}
		},
		markCopied: (emails) =>
			share && change(share.itemId, emails, { isCopied: true }),
	};
	return (
		<LinksContext.Provider value={links}>{children}</LinksContext.Provider>
	);
}
