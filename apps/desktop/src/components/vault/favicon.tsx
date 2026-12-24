import {
	VaultFavicon,
	type VaultFaviconProps,
} from "@/components/old-ui/favicon";
import { readCurrentAuthServerUrl } from "@/lib/auth-server";

type FaviconProps = Omit<VaultFaviconProps, "defaultServerUrl">;

export function Favicon(props: FaviconProps) {
	return (
		<VaultFavicon
			{...props}
			defaultServerUrl={readCurrentAuthServerUrl() ?? undefined}
		/>
	);
}
