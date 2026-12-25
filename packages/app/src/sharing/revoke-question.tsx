import { errorText, isCancelled } from "@bittery/client-runtime/presentation";
import { useI18n } from "@bittery/i18n/react";
import { Question } from "@bittery/ui";
import { type ReactNode, useState } from "react";
import { useToast } from "../frame/messages";

/** Asks before a link opens nothing any more, because nobody can take that back. */
export function useRevoke<Link>(revoke: (link: Link) => Promise<unknown>): {
	askToRevoke: (link: Link, title: string) => void;
	question: ReactNode;
} {
	const { m } = useI18n();
	const toast = useToast();
	const [isOpen, setIsOpen] = useState(false);
	// The words stay while the question goes away.
	const [asked, setAsked] = useState<{ link: Link; title: string } | null>(
		null,
	);
	const [isRevoking, setIsRevoking] = useState(false);
	const run = async () => {
		if (!asked) return;
		setIsRevoking(true);
		try {
			await revoke(asked.link);
			toast(m.share_revoked());
			setIsOpen(false);
		} catch (error) {
			if (!isCancelled(error)) toast.error(errorText(error));
		} finally {
			setIsRevoking(false);
		}
	};
	return {
		askToRevoke: (link, title) => {
			setAsked({ link, title });
			setIsOpen(true);
		},
		question: (
			<Question
				open={isOpen}
				onOpenChange={setIsOpen}
				title={m.share_revoke_title({ title: asked?.title ?? "" })}
				description={m.share_revoke_text()}
				cancelLabel={m.cancel()}
				confirmLabel={m.share_revoke()}
				isDangerous
				staysOpen
				busy={isRevoking && m.share_revoking()}
				onConfirm={() => void run()}
			/>
		),
	};
}
