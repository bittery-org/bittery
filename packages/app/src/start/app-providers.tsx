import type { RuntimeClient } from "@bittery/client-runtime/client";
import { RuntimeProvider } from "@bittery/client-runtime/react";
import { I18nProvider } from "@bittery/i18n/react/browser";
import { type QueryClient, QueryClientProvider } from "@tanstack/react-query";
import type { ReactNode } from "react";
import { TellLanguage } from "./tell-language";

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
					<TellLanguage />
					{children}
				</RuntimeProvider>
			</QueryClientProvider>
		</I18nProvider>
	);
}
