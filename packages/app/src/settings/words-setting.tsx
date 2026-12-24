import { useI18n } from "@bittery/i18n/react";
import { IconMessage } from "@bittery/ui/icons";
import { KeyWords } from "../team/key-words";
import { SettingRow, SettingText, settingStack } from "./setting-row";

/** The own eight words. Whoever gives this person a Vault can look at the same ones. */
export function WordsSetting() {
	const { m } = useI18n();
	return (
		<SettingRow
			id="words"
			sign={<IconMessage />}
			name={m.own_words()}
			state={m.own_words_said()}
		>
			<div className={settingStack}>
				<SettingText>{m.own_words_what()}</SettingText>
				<KeyWords />
				<SettingText className="mt-1 mb-0">
					{m.own_words_no_password()}
				</SettingText>
			</div>
		</SettingRow>
	);
}
