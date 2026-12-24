import { useRuntimeOperations } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { IconImport } from "@bittery/ui/icons";
import { useEffect } from "react";
import { useLoss } from "../frame/leaving";
import {
	ChooseFile,
	ChooseProvider,
	Done,
	Found,
	Running,
} from "../import/import-steps";
import type { Importing } from "../import/use-import";
import { useItems } from "../items/items-provider";
import { SettingRow } from "./setting-row";
import { useSettings } from "./settings-context";

/** The import belongs to the page, so it goes on while its card is closed. */
export function ImportSetting({ importing }: { importing: Importing }) {
	const { m } = useI18n();
	const { accountId } = useItems();
	const { openId } = useSettings();
	const operations = useRuntimeOperations(accountId);
	const { state, reset } = importing;
	const isOpen = openId === "import";
	// What somebody has only looked at is not kept. An import that has begun is.
	useEffect(() => {
		if (!isOpen && state.at !== "running" && state.at !== "provider") reset();
	}, [isOpen, state.at, reset]);

	const isRunning = state.at === "running";
	useLoss(
		isRunning
			? {
					title: m.import_leave_question(),
					text: m.import_leave_text(),
					leave: m.import_leave(),
					stay: m.import_stay(),
				}
			: null,
	);
	const isSending =
		operations.state === "ready" &&
		operations.value.operations.some(
			({ kind, resolution }) =>
				kind === "importItems" && resolution === "pending",
		);
	return (
		<SettingRow
			id="import"
			sign={<IconImport />}
			name={m.import_name()}
			state={
				isRunning && state.isHeld
					? m.import_is_held()
					: isRunning || isSending
						? m.import_is_running()
						: m.import_what()
			}
		>
			{state.at === "provider" && (
				<ChooseProvider onChoose={importing.choose} />
			)}
			{state.at === "file" && (
				<ChooseFile
					{...state}
					onFile={(file) => void importing.read(file, state.providerId)}
					onBack={importing.back}
				/>
			)}
			{state.at === "found" && (
				<Found
					{...state}
					onTarget={importing.setTarget}
					onStart={importing.start}
					onBack={importing.back}
				/>
			)}
			{state.at === "running" && (
				<Running {...state} onHold={importing.hold} onGoOn={importing.goOn} />
			)}
			{state.at === "done" && <Done report={state.report} />}
		</SettingRow>
	);
}
