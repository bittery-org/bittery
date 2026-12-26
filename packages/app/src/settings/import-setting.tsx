import { useRuntimeOperations } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { IconImport } from "@bittery/ui/icons";
import { useEffect } from "react";
import { useLoss } from "../frame/leaving";
import {
	isHandedOver,
	useBegunImports,
	withArrived,
} from "../import/import-memory";
import {
	ChooseFile,
	ChooseProvider,
	Done,
	Elsewhere,
	Found,
	Running,
} from "../import/import-steps";
import { ShortForms } from "../import/short-forms-step";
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
	const { state, suggestions, reset } = importing;
	// What Core has completely needs nobody any more.
	const noted = useBegunImports(accountId).filter((it) => !isHandedOver(it));
	const begun =
		operations.state === "ready"
			? noted.map((it) => ({
					...it,
					parts: it.parts.map((part) =>
						withArrived(part, operations.value.operations),
					),
				}))
			: noted;
	const isOpen = openId === "import";
	// What somebody has only looked at is not kept. An import that has begun is.
	useEffect(() => {
		if (!isOpen && state.at !== "running" && state.at !== "provider") reset();
	}, [isOpen, state.at, reset]);

	const isRunning = state.at === "running";
	const isElsewhere = state.at === "elsewhere";
	// Whoever has only chosen an old file again has nothing to lose yet, and what Core has it brings itself.
	useLoss(
		isRunning && !state.isFromBefore && !state.progress.isHandedOver
			? {
					title: m.import_leave_question(),
					text: m.import_leave_text(),
					leave: m.import_leave(),
					stay: m.import_stay(),
					isOfPage: true,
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
					: isRunning || isElsewhere || isSending
						? m.import_is_running()
						: begun.length > 0
							? m.import_is_open()
							: m.import_what()
			}
		>
			{state.at === "provider" && (
				<ChooseProvider
					begun={begun}
					isOverElsewhere={state.isOverElsewhere}
					onChoose={importing.choose}
					onForget={importing.forget}
				/>
			)}
			{state.at === "file" && (
				<ChooseFile
					{...state}
					onFile={(file, others) =>
						void importing.read(file, state.providerId, others)
					}
					onUnlock={(file, password, keyFile) =>
						void importing.read(file, state.providerId, [], {
							password,
							keyFile,
						})
					}
					onBack={importing.back}
				/>
			)}
			{state.at === "found" && (
				<Found
					{...state}
					targets={importing.targets}
					onTarget={importing.setTarget}
					suggestionCount={suggestions.length}
					onNext={importing.askShortForms}
					onStart={() => importing.start(false)}
					onBack={importing.back}
				/>
			)}
			{state.at === "shortForms" && (
				<ShortForms
					suggestions={suggestions}
					onChange={importing.setSuggestion}
					onStart={importing.start}
					onBack={importing.back}
				/>
			)}
			{state.at === "running" && (
				<Running
					{...state}
					targets={importing.targets}
					onTarget={importing.setTarget}
					onHold={importing.hold}
					onGoOn={importing.goOn}
					onStartOver={importing.startOver}
				/>
			)}
			{isElsewhere && <Elsewhere onBack={reset} />}
			{state.at === "done" && <Done {...state} />}
		</SettingRow>
	);
}
