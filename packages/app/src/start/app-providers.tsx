import type { RuntimeClient } from "@bittery/client-runtime/client";
import { RuntimeProvider } from "@bittery/client-runtime/react";
import { I18nProvider } from "@bittery/i18n/react/browser";
import { type QueryClient, QueryClientProvider } from "@tanstack/react-query";
import type { ReactNode } from "react";
import { useForgottenImports } from "../import/import-memory";

/** What every page needs around it. */
export function AppProviders({
	queryClient,
	runtimeClient,
	children,
}: {
	queryClient: QueryClient;
	runtimeClient: RuntimeClient;
	children: ReactNode;
}) {
	return (
		<I18nProvider>
			<QueryClientProvider client={queryClient}>
				<RuntimeProvider client={runtimeClient}>
					<Forgetting />
					{children}
				</RuntimeProvider>
			</QueryClientProvider>
		</I18nProvider>
	);
}

/** This Device keeps nothing about an Account that is not here any more. */
function Forgetting() {
	useForgottenImports();
	return null;
}
