import { useI18n } from "@bittery/i18n/react";
import { CopyButton, copyText, IconButton } from "@bittery/ui";
import { IconEye, IconEyeOff } from "@bittery/ui/icons";
import { type ReactNode, useState } from "react";
import { useToast } from "../frame/messages";
import { AddressCode } from "./address-code";

const HIDDEN = "•••• •••• •••• •••• ••••";

/** Copies the whole address. It opens the Server, so it leaves the clipboard again like a password. */
export function useCopyAddress(place: string, onCopied?: () => void) {
	const { m } = useI18n();
	const toast = useToast();
	return async (address: string) => {
		try {
			await copyText(address, {
				place,
				isSecret: true,
				announcement: m.item_copied_secret({ label: m.address_name() }),
			});
			onCopied?.();
		} catch {
			toast.error(m.copy_failed());
		}
	};
}

/** The whole address of the Server. Its secret part stays hidden until somebody asks. */
export function AddressToCopy({
	address,
	place,
	label,
	showCode = false,
}: {
	address: string;
	/** The same as in `copyText`. */
	place: string;
	label: ReactNode;
	showCode?: boolean;
}) {
	const { m } = useI18n();
	const [isShown, setIsShown] = useState(false);
	const copy = useCopyAddress(place);
	const at = address.indexOf("#") + 1;
	const secret = address.slice(at);
	return (
		<div className="relative grid min-h-18 grid-cols-[minmax(0,1fr)_auto] items-center gap-x-4 rounded-in bg-well px-4 py-3.5 shadow-well phone:grid-cols-1 phone:py-4">
			<div>
				<p className="text-ink-quiet text-tiny leading-4.5 phone:leading-5">
					{label}
				</p>
				<p
					data-testid="whole-address"
					className="select-all font-mono text-small leading-5 [overflow-wrap:anywhere]"
				>
					{address.slice(0, at)}
					{isShown ? (
						secret
					) : (
						<span aria-hidden className="select-none text-ink-quiet">
							{HIDDEN}
						</span>
					)}
				</p>
			</div>
			<div className="flex items-center gap-2 phone:mt-3.5 phone:*:last:flex-1">
				<IconButton
					label={isShown ? m.address_hide() : m.address_show()}
					onClick={() => setIsShown(!isShown)}
				>
					{isShown ? <IconEyeOff /> : <IconEye />}
				</IconButton>
				<CopyButton
					place={place}
					size="big"
					onClick={() => void copy(address)}
					className="phone:h-12 phone:text-row"
				>
					{m.address_copy()}
				</CopyButton>
			</div>
			{showCode && isShown && (
				<div className="col-span-full mt-3">
					<AddressCode key={address} address={address} />
				</div>
			)}
		</div>
	);
}
