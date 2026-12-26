import {
	detectOS,
	getPrimaryDownloadForOS,
	RELEASES_PAGE_URL,
} from "@bittery/shared/releases";
import { Download } from "lucide-react";
import { useSyncExternalStore } from "react";
import { Button } from "@/components/ui/button";

const LABELS = {
	macos: "Download for macOS",
	windows: "Download for Windows",
	linux: "Download for Linux",
	unknown: "Download Desktop",
};

const subscribeToNothing = () => () => {};

/** Offers the download for this computer once the page runs in the browser. */
export function DesktopDownloadButton() {
	// The server cannot know the platform, so the first render must not name one.
	const os = useSyncExternalStore(
		subscribeToNothing,
		detectOS,
		() => "unknown" as const,
	);

	return (
		<Button
			size="lg"
			className="gap-2 rounded-full px-7"
			render={
				<a
					href={getPrimaryDownloadForOS(os)?.url ?? RELEASES_PAGE_URL}
					target="_blank"
					rel="noopener noreferrer"
				/>
			}
		>
			<Download className="size-4" />
			{LABELS[os]}
		</Button>
	);
}
