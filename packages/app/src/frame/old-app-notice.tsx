import { useI18n } from "@bittery/i18n/react";
import { apiQueries } from "@bittery/shared/api-query";
import { isNewerRelease } from "@bittery/shared/releases";
import { StatusLine } from "@bittery/ui";
import { IconDownload } from "@bittery/ui/icons";
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { usePlatform } from "../platform";

/** The page with the newer app, if the Server of this Account is newer than the app. Nobody else is asked. */
export function useNewerApp(): string | null {
	const { publicApi, releasesUrl, serverUrl, version } = usePlatform();
	const [api] = useState(publicApi);
	const query = apiQueries.meta(api);
	const { data } = useQuery({
		...query,
		// Each Account can have a Server of its own.
		queryKey: [...query.queryKey, serverUrl],
		enabled: releasesUrl !== undefined && version !== undefined,
		// Without an answer nothing is said.
		meta: { showsOwnError: true },
	});
	if (!releasesUrl || !version || !data) return null;
	return isNewerRelease(data.serverRelease, version) ? releasesUrl : null;
}

/** Above every page, as long as the app is older than its Server. */
export function OldAppLine() {
	const newerApp = useNewerApp();
	const { m } = useI18n();
	if (!newerApp) return null;
	return (
		<StatusLine sign={<IconDownload />}>
			{m.app_is_old()} <NewerAppLink url={newerApp} />
		</StatusLine>
	);
}

export function NewerAppLink({ url }: { url: string }) {
	const { m } = useI18n();
	return (
		<a
			href={url}
			target="_blank"
			rel="noopener noreferrer"
			className="rounded-in underline decoration-line-strong underline-offset-[0.1875rem] hover:text-ink"
		>
			{m.app_get_new()}
		</a>
	);
}
