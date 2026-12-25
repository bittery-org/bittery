import { useI18n } from "@bittery/i18n/react";
import { CopyButton, copyText } from "@bittery/ui";
import type { ReactNode } from "react";
import { useToast } from "../frame/messages";

/** A link that somebody sends to another person, with the one button for that. */
export function LinkToCopy({
	url,
	place,
	name,
	label,
	testId,
	onCopied,
}: {
	url: string;
	/** The same as in `copyText`. */
	place: string;
	/** What was copied: "Share link". */
	name: string;
	/** Above the link. */
	label?: ReactNode;
	testId: string;
	onCopied?: () => void;
}) {
	const { m } = useI18n();
	const toast = useToast();
	const copy = async () => {
		try {
			await copyText(url, {
				place,
				isSecret: true,
				announcement: m.item_copied_secret({ label: name }),
			});
			onCopied?.();
		} catch {
			toast.error(m.copy_failed());
		}
	};
	return (
		<div className="relative -mx-inset mb-1 grid min-h-18 grid-cols-[minmax(0,1fr)_auto] items-center gap-x-4 rounded-in bg-well py-3.5 pr-4 pl-inset shadow-well phone:mx-0 phone:grid-cols-1 phone:p-4">
			<div>
				{label && (
					<p className="text-ink-quiet text-tiny leading-4.5 phone:leading-5">
						{label}
					</p>
				)}
				<p
					data-testid={`${testId}-link-value`}
					className="select-all pr-5 font-mono text-small leading-5 [overflow-wrap:anywhere] phone:pr-0"
				>
					{url}
				</p>
			</div>
			<CopyButton
				place={place}
				variant="main"
				size="big"
				autoFocus
				data-first-focus=""
				data-testid={`${testId}-copy-button`}
				onClick={() => void copy()}
				className="phone:mt-3.5 phone:h-12 phone:text-row"
			>
				{m.share_copy()}
			</CopyButton>
		</div>
	);
}
