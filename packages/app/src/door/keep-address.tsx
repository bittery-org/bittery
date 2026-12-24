import { useRuntimeServerAddress } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { CopyButton, Notice } from "@bittery/ui";
import { IconKey } from "@bittery/ui/icons";
import { useState } from "react";
import { useItems } from "../items/items-provider";
import { usePlatform } from "../platform";
import { useCopyAddress } from "./address-to-copy";
import { OpenInDesktop } from "./open-in-desktop";

const PLACE = "bittery_address_offered";

/** Without storage nobody could make it go away for good, so it does not come at all. */
function wasOffered(accountId: string | null): boolean {
	try {
		return (localStorage.getItem(PLACE) ?? "")
			.split(" ")
			.includes(accountId ?? "");
	} catch {
		return true;
	}
}

function remember(accountId: string | null) {
	try {
		const known = localStorage.getItem(PLACE);
		localStorage.setItem(PLACE, [known, accountId].filter(Boolean).join(" "));
	} catch {
		// See above.
	}
}

/**
 * Once after the first sign-in in a browser. It loses the way in together with its data, and nobody sees
 * in the address bar that something is missing there. An app keeps the address itself.
 */
export function KeepAddress() {
	const { accountId } = useItems();
	const { opensInDesktopApp } = usePlatform();
	const [isOver, setIsOver] = useState(() => wasOffered(accountId));
	if (!opensInDesktopApp || isOver) return null;
	return (
		<Offer
			onDone={() => {
				remember(accountId);
				setIsOver(true);
			}}
			onCopied={() => remember(accountId)}
		/>
	);
}

function Offer({
	onDone,
	onCopied,
}: {
	onDone: () => void;
	onCopied: () => void;
}) {
	const { m } = useI18n();
	const read = useRuntimeServerAddress();
	const copy = useCopyAddress("keep-address", onCopied);
	if (read.status !== "ready") return null;
	const { address } = read.data;
	return (
		<Notice
			sign={<IconKey />}
			title={m.address_keep_title()}
			isTall
			onHide={onDone}
			data-testid="keep-address"
			className="mt-1"
		>
			{m.address_keep_text()}
			<span className="mt-3 mb-1 flex flex-wrap gap-2">
				<CopyButton
					place="keep-address"
					variant="main"
					onClick={() => void copy(address)}
				>
					{m.address_copy()}
				</CopyButton>
				<OpenInDesktop address={address} className="phone:hidden" />
			</span>
		</Notice>
	);
}
