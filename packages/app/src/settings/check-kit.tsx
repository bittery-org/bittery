import { errorText } from "@bittery/client-runtime/presentation";
import { useI18n } from "@bittery/i18n/react";
import { Button } from "@bittery/ui";
import { useState } from "react";
import { useToast } from "../frame/messages";
import { useItems } from "../items/items-provider";
import { LastCharactersField } from "../kit/last-characters";
import { useCheckKit } from "../kit/use-check-kit";
import { useAttempt } from "../outside/use-attempt";
import { KitStep } from "./kit-step";
import { SettingEnd, SettingForm } from "./setting-row";

/** Whoever says that they have the sheet looks at it once. */
export function CheckKit({
	isNew = false,
	onMissing,
	onDone,
}: {
	/** The sheet was made a moment ago. */
	isNew?: boolean;
	onMissing?: () => void;
	onDone: () => void;
}) {
	const { m } = useI18n();
	const toast = useToast();
	const checkKit = useCheckKit();
	const { accountId } = useItems();
	const checking = useAttempt();
	const [typed, setTyped] = useState("");
	const [error, setError] = useState<string>();
	const check = () =>
		checking.run(async () => {
			try {
				if (await checkKit(accountId ?? "", typed)) {
					onDone();
					return void toast(m.kit_check_done());
				}
				setError(m.kit_check_wrong());
			} catch (cause) {
				setError(errorText(cause));
			}
			document.getElementById("last-characters")?.focus();
		});
	return (
		<SettingForm onSubmit={check} data-testid="kit-check-form">
			<KitStep
				lead={isNew ? m.kit_check_title() : m.kit_check_look()}
				text={m.kit_check_type()}
			>
				<LastCharactersField
					value={typed}
					onChange={(next) => {
						setError(undefined);
						setTyped(next);
					}}
					error={error}
				/>
			</KitStep>
			<SettingEnd className="phone:flex-col-reverse phone:*:w-full phone:*:flex-none">
				{isNew ? (
					<Button onClick={onDone}>{m.later()}</Button>
				) : (
					<Button onClick={onMissing}>{m.kit_not_found()}</Button>
				)}
				<Button
					type="submit"
					variant="main"
					busy={checking.isRunning && m.kit_check_busy()}
				>
					{m.kit_check()}
				</Button>
			</SettingEnd>
		</SettingForm>
	);
}
