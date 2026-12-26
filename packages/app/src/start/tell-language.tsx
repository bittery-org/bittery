import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { useEffect } from "react";

/**
 * Tells Core which language the page speaks, so that the emails of the Server speak it too. Core starts
 * with the first question to it, so this stands only on pages that work with an Account.
 */
export function TellLanguage() {
	const { locale } = useI18n();
	const client = useRuntimeClient();
	useEffect(() => {
		// Without an answer the emails come in the language of the browser.
		void client.setLanguage(locale).catch(() => {});
	}, [client, locale]);
	return null;
}
