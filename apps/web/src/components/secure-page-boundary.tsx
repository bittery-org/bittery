import { MessagePage } from "@bittery/app";
import { IconLockOpen } from "@bittery/ui/icons";
import { type ReactNode, useSyncExternalStore } from "react";
import { useI18n } from "@/providers/i18n-provider";

/**
 * A browser gives a page over plain HTTP from another computer neither the locks nor the cryptography
 * that the Runtime needs. Nothing works there, so the page says that instead of failing at each step.
 */
export function SecurePageBoundary({ children }: { children: ReactNode }) {
	const { m } = useI18n();
	const isSecure = useSyncExternalStore(
		() => () => {},
		() => window.isSecureContext,
		() => true,
	);
	if (isSecure) return children;
	return (
		<MessagePage
			sign={<IconLockOpen />}
			title={m.insecure_page_title()}
			text={m.insecure_page_description()}
		/>
	);
}
