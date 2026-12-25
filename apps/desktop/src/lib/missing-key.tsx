import { MessagePage } from "@bittery/app";
import { I18nProvider, useI18n } from "@bittery/i18n/react/browser";
import { Button } from "@bittery/ui";
import { IconRefresh, IconTriangleAlert } from "@bittery/ui/icons";
import { restart } from "./native";

/** Instead of the app, as long as the system does not hand over the key. Only a new start asks again. */
export function MissingKey() {
	return (
		<I18nProvider>
			<Page />
		</I18nProvider>
	);
}

function Page() {
	const { m } = useI18n();
	return (
		<MessagePage
			sign={<IconTriangleAlert />}
			title={m.desktop_key_missing_title()}
			text={m.desktop_key_missing_text()}
		>
			<Button variant="main" size="wide" onClick={() => void restart()}>
				<IconRefresh />
				{m.outside_silent_retry()}
			</Button>
		</MessagePage>
	);
}
