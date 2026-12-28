import { useRuntimeSession } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, cn, noticeLook } from "@bittery/ui";
import { usePlatform } from "../platform";

/** Whoever runs the Server has given it a new secret. Everything here stays and waits. */
export function NewAddressNotice() {
	const { m } = useI18n();
	const { onNewAddress, onRepairAddress } = usePlatform();
	const session = useRuntimeSession();
	const reason = session.state === "unlocked" ? session.waitingReason : null;
	const isClosed = reason === "serverClosed" || reason === "serverKeyMismatch";
	return (
		<div
			data-testid="new-address-notice"
			className={cn(isClosed && noticeLook)}
		>
			{/* Always there, so that a screen reader announces the text when it comes. */}
			<p role="status" className="min-w-0 flex-1 basis-56">
				{reason === "serverKeyMismatch"
					? m.error_server_key_mismatch()
					: isClosed
						? m.door_new_address()
						: null}
			</p>
			{reason === "serverKeyMismatch" && onRepairAddress && (
				<Button onClick={onRepairAddress}>{m.private_routes()}</Button>
			)}
			{isClosed && onNewAddress && (
				<Button onClick={onNewAddress}>
					{reason === "serverKeyMismatch"
						? m.private_pair_again()
						: m.door_new_address_action()}
				</Button>
			)}
		</div>
	);
}
