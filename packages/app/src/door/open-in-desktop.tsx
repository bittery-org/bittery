import { useI18n } from "@bittery/i18n/react";
import { Button } from "@bittery/ui";
import { IconMonitor } from "@bittery/ui/icons";
import { usePlatform } from "../platform";

/**
 * The scheme of the app. `bittery:` is another one that nobody registers, because Emergency Kits carry
 * keys in it.
 */
const desktopLink = (address: string) =>
	`bittery-app:open?server=${encodeURIComponent(address)}`;

/** A browser does not say whether an app has answered. So the way with the clipboard stands beside it. */
export function OpenInDesktop({
	address,
	className,
}: {
	address: string;
	className?: string;
}) {
	const { m } = useI18n();
	if (!usePlatform().opensInDesktopApp) return null;
	return (
		<Button
			className={className}
			// No link: its address would show the secret at the edge of the window.
			onClick={() => window.location.assign(desktopLink(address))}
		>
			<IconMonitor />
			{m.address_in_desktop()}
		</Button>
	);
}
