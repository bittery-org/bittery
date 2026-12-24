import { useRuntimeSession } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, cn, noticeLook } from "@bittery/ui";
import { usePlatform } from "../platform";

/** Whoever runs the Server has given it a new secret. Everything here stays and waits. */
export function NewAddressNotice() {
	const { m } = useI18n();
	const { onNewAddress } = usePlatform();
	const session = useRuntimeSession();
	const isClosed =
		session.state === "unlocked" && session.waitingReason === "serverClosed";
	return (
		<div
			data-testid="new-address-notice"
			className={cn(isClosed && noticeLook)}
		>
			{/* Always there, so that a screen reader announces the text when it comes. */}
			<p role="status" className="min-w-0 flex-1 basis-56">
				{isClosed ? m.door_new_address() : null}
			</p>
			{isClosed && onNewAddress && (
				<Button onClick={onNewAddress}>{m.door_new_address_action()}</Button>
			)}
		</div>
	);
}
