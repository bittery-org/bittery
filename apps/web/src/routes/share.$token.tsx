import { ApiError, isApiErrorStatus } from "@bittery/api-contract";
import { useServerSendsMail } from "@bittery/app";
import {
	BrokenLink,
	ClosedLink,
	LinkForOne,
	type LinkProblem,
	SharedItem,
	SharedLinkPage,
} from "@bittery/app/shared-link";
import { formatDate } from "@bittery/i18n/format/browser";
import { m } from "@bittery/i18n/paraglide/messages";
import { useI18n } from "@bittery/i18n/react";
import { apiQueries } from "@bittery/shared/api-query";
import type { SharedItemPayload } from "@bittery/shared/types";
import { toast } from "@bittery/ui";
import { useQuery } from "@tanstack/react-query";
import { createFileRoute } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { getServerUrl } from "@/lib/auth-server";
import {
	isOneTimeShareLink,
	resolveShareAccessStage,
	type ShareAccessStage,
} from "@/lib/share-access-gate";
import { loadShareOpener, readShareKey, shareLinkApi } from "@/lib/share-link";

export const Route = createFileRoute("/share/$token")({
	component: SharedLink,
	head: () => ({ meta: [{ title: m.share_page_meta_title() }] }),
});

/** Why the last try to open the link failed. */
type Failure = Extract<LinkProblem, "broken" | "offline" | "lost">;

function SharedLink() {
	// The words follow the language.
	useI18n();
	const { token } = Route.useParams();
	const [api] = useState(shareLinkApi);
	const [shareKey] = useState(() => readShareKey(window.location.href));
	const [item, setItem] = useState<SharedItemPayload | null>(null);
	const [failure, setFailure] = useState<Failure | null>(null);
	const [isOpening, setIsOpening] = useState(false);
	const sendsMail = useServerSendsMail(shareLinkApi, getServerUrl());
	const query = useQuery({
		...apiQueries.shares.public(api, token),
		// What is open stays open. A link that opens once is used up by now, and the answer would take the
		// data away from somebody who only went to another tab.
		enabled: item === null,
		retry: (failures, error) => !(error instanceof ApiError) && failures < 1,
		networkMode: "always",
		meta: { showsOwnError: true },
	});
	const link = query.data;

	const canOpen = link?.valid === true && shareKey !== null;
	// In the background, so that the page stands first and opening the link is quick. A failure shows
	// when the person opens it.
	useEffect(() => {
		if (canOpen) void loadShareOpener().catch(() => {});
	}, [canOpen]);

	/**
	 * Asking for the Item uses up a link that opens once, so what opens it has to be here before. The
	 * Server refuses with an answer. Without one nobody knows whether the link is used up.
	 */
	const open = async (
		access: () => ReturnType<typeof api.share.access>,
	): Promise<unknown> => {
		if (shareKey === null) return;
		setIsOpening(true);
		setFailure(null);
		let hasAsked = false;
		try {
			const openItem = await loadShareOpener();
			hasAsked = true;
			const { data } = await access();
			try {
				setItem(openItem(shareKey, data));
			} catch {
				setFailure("broken");
			}
			return;
		} catch (error) {
			if (error instanceof ApiError) return error;
			setFailure(hasAsked ? "lost" : "offline");
			return;
		} finally {
			setIsOpening(false);
		}
	};
	/** The link may have been used up or taken back while this page was open. Then the page says so itself. */
	const wordFor = async (refused: unknown) => {
		const { data } = await query.refetch();
		return data?.valid ? refusal(refused) : null;
	};
	const openForAnybody = async () => {
		const refused = await open(() => api.share.access(token));
		const word = refused === undefined ? null : await wordFor(refused);
		if (word) toast.error(word);
	};
	const tryAgain = () => {
		setFailure(null);
		void query.refetch();
	};

	const stage = resolveShareAccessStage({
		linkInfoStatus: query.isLoading
			? "loading"
			: query.error
				? "error"
				: "ready",
		linkInfo: link,
		hasShareKey: shareKey !== null,
		revealPending: isOpening,
		hasDecryptedItem: item !== null,
		hasFailure: failure !== null,
	});
	const opensOnce = isOneTimeShareLink(link);
	const from = link?.senderName?.trim() || null;

	const content = () => {
		if (stage === "loading") return <div className="h-80" />;
		if (stage === "revealed" && item)
			return (
				<SharedItem
					item={item}
					from={from}
					opensOnce={opensOnce}
					until={
						link?.expiresAt
							? formatDate(new Date(link.expiresAt), {
									day: "numeric",
									month: "long",
								})
							: null
					}
				/>
			);
		if (stage === "email-verification" && sendsMail !== false)
			return (
				<LinkForOne
					from={from}
					opensOnce={opensOnce}
					onSendCode={async (email) => {
						try {
							await api.share.verifyEmail(token, { email });
							return null;
						} catch (error) {
							return wordFor(error);
						}
					}}
					onOpen={async (email, code) => {
						const refused = await open(() =>
							api.share.emailAccess(token, { email, code }),
						);
						return refused === undefined ? null : wordFor(refused);
					}}
				/>
			);
		if (stage === "gate" || stage === "revealing")
			return (
				<ClosedLink
					from={from}
					opensOnce={opensOnce}
					isOpening={isOpening}
					onOpen={() => void openForAnybody()}
				/>
			);
		return (
			<BrokenLink
				from={from}
				problem={problemOf(stage, link?.reason, query.error, failure)}
				isTrying={query.isFetching}
				onTryAgain={tryAgain}
			/>
		);
	};

	return (
		<SharedLinkPage
			serverUrl={getServerUrl()}
			stage={stage === "revealing" ? "gate" : stage}
			isWide={stage === "revealed"}
		>
			{content()}
		</SharedLinkPage>
	);
}

function problemOf(
	stage: ShareAccessStage,
	reason: string | null | undefined,
	error: unknown,
	failure: Failure | null,
): LinkProblem {
	if (stage === "missing-key") return "cut";
	if (stage === "email-verification") return "noMail";
	if (failure) return failure;
	if (stage === "link-not-found")
		return isUnknownLink(error) ? "unknown" : "offline";
	if (reason === "expired" || reason === "revoked") return reason;
	return reason === "exhausted" ? "used" : "unknown";
}

/** The Server has no such link, or this can not be one. */
const isUnknownLink = (error: unknown) =>
	isApiErrorStatus(error, 404) || isApiErrorStatus(error, 400);

/** For a recipient a refusal is about the address or the code, and never about a role. */
function refusal(error: unknown): string {
	if (isApiErrorStatus(error, 429)) return m.error_too_often();
	if (isApiErrorStatus(error, 400) || isApiErrorStatus(error, 403))
		return m.share_page_refused();
	return m.error_server_problem();
}
