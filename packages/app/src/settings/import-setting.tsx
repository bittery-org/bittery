import { useRuntimeOperations } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Question } from "@bittery/ui";
import { IconImport } from "@bittery/ui/icons";
import { useBlocker } from "@tanstack/react-router";
import { useEffect } from "react";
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
	const leaving = useBlocker({
		shouldBlockFn: ({ current, next }) =>
			isRunning && current.pathname !== next.pathname,
		enableBeforeUnload: isRunning,
		withResolver: true,
	});
	const isSending =
		operations.state === "ready" &&
		operations.value.operations.some(
			({ kind, resolution }) =>
				kind === "importItems" && resolution === "pending",
		);
	return (
		<>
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
			<Question
				open={leaving.status === "blocked"}
				onOpenChange={(open) => !open && leaving.reset?.()}
				testId="leave-import-question"
				title={m.import_leave_question()}
				description={m.import_leave_text()}
				cancelLabel={m.import_stay()}
				confirmLabel={m.import_leave()}
				onConfirm={() => leaving.proceed?.()}
			/>
		</>
	);
}
