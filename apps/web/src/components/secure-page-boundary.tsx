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
		<main className="flex min-h-dvh items-center justify-center bg-background p-6">
			<section
				role="alert"
				className="max-w-md space-y-4 rounded-lg border bg-card p-6"
			>
				<h1 className="font-semibold text-lg">{m.insecure_page_title()}</h1>
				<p className="text-muted-foreground text-sm">
					{m.insecure_page_description()}
				</p>
			</section>
		</main>
	);
}
