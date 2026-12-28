import { I18nProvider, useI18n } from "@bittery/i18n/react/browser";
import { Toaster } from "@bittery/ui";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { useEffect } from "react";
import { createRoot } from "react-dom/client";
import { SharedLink } from "./lib/share-recipient";
import "./recipient.css";

const theme = matchMedia("(prefers-color-scheme: dark)");
const apply = () =>
	document.documentElement.classList.toggle("dark", theme.matches);
apply();
theme.addEventListener("change", apply);

function Recipient() {
	const { m, locale } = useI18n();
	useEffect(() => {
		document.title = m.share_page_meta_title({}, { locale });
	}, [m, locale]);
	return (
		<SharedLink
			token={location.pathname.slice("/share/".length)}
			sendsMail={document.body.dataset.mail === "true"}
		/>
	);
}

createRoot(document.body).render(
	<I18nProvider>
		<QueryClientProvider client={new QueryClient()}>
			<Recipient />
			<Toaster />
		</QueryClientProvider>
	</I18nProvider>,
);
