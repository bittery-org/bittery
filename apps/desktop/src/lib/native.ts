/**
 * What the page may ask of the Tauri process: every command, once, with its types. The shapes come from
 * `src-tauri/src/tauri_api.rs` (ADR 0012, `pnpm -F desktop generate:bindings`), and which window may
 * call them stands in `src-tauri/capabilities/default.json`.
 */

import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import type {
	AnswerBrowserArgs,
	AskServerArgs,
	BackupAccountArgs,
	BrowserLink,
	BrowserQuestion,
	ConnectBrowsersArgs,
	CopyToClipboardArgs,
	OutsideLinks,
	PrivateAccessStatus,
	PrivateAccessStatusArgs,
	RestoreBackupArgs,
	RuntimeBridgeAttachment,
	RuntimeBridgeCallArgs,
	RuntimeBridgeCancelArgs,
	RuntimeBridgeConnectionArgs,
	RuntimeBridgeMessage,
	ServerAnswer,
	ServerLink,
	SetOutsideLinksArgs,
	StartPrivateAccessArgs,
	TellBrowsersArgs,
} from "../generated/tauri-commands";

/** Only the questions that `ask_server.rs` names get through. */
export const askServer = (question: AskServerArgs) =>
	invoke<ServerAnswer>("ask_server", { question });

/** Starts the Server, or returns its whole address if it is already running. */
export const startLocalServer = () => invoke<string>("start_local_server");

export const privateAccessStatus = (scan: boolean) =>
	invoke<PrivateAccessStatus>("private_access_status", {
		scan,
	} satisfies PrivateAccessStatusArgs);
export const requestPrivateNetworks = () =>
	invoke<void>("request_private_networks");
export const startPrivateAccess = (args: StartPrivateAccessArgs) =>
	invoke<void>("start_private_access", { ...args });
export const stopPrivateAccess = () => invoke<void>("stop_private_access");
export const chooseBackupFolder = (args: BackupAccountArgs) =>
	invoke<boolean>("choose_backup_folder", { args });
export const backUpNow = (args: BackupAccountArgs) =>
	invoke<void>("back_up_now", { args });
export const moveServer = (args: BackupAccountArgs) =>
	invoke<void>("move_server", { args });
export const restoreBackup = (args: RestoreBackupArgs) =>
	invoke<string | null>("restore_backup", { args });

/** Stop a temporary Server when the person goes back before completing signup. */
export const abandonLocalSetup = () => invoke<void>("abandon_local_setup");

/** Start in the background if Core has a local Account. */
export const resumeLocalServer = () => invoke<void>("resume_local_server");

/** null means the saved address could not be read and can still be removed. */
export const outsideLinks = () => invoke<OutsideLinks | null>("outside_links");
export const setOutsideLinks = (args: SetOutsideLinksArgs) =>
	invoke<void>("set_outside_links", { ...args });

/** A Server that a link in a browser named, once. Nothing was sent to it yet. */
export const takeServerLink = () =>
	invoke<ServerLink | null>("take_server_link");

export const listenServerLink = (listener: () => void) =>
	getCurrentWebview().listen<null>("server-link", () => listener());

/** The Tauri process clears a secret by itself, so nothing has to happen here afterwards. */
export const copyToClipboard = (args: CopyToClipboardArgs) =>
	invoke<void>("copy_to_clipboard", { ...args });

/**
 * Asks where the file goes. `false` means that the person changed their mind. What Bittery has not made
 * itself gets the mark of a download.
 */
export async function saveFile(
	file: Blob,
	name: string,
	{ isOwn }: { isOwn: boolean },
): Promise<boolean> {
	return invoke<boolean>("save_file", await file.arrayBuffer(), {
		headers: {
			"file-name": encodeURIComponent(name),
			...(isOwn && { "is-own": "true" }),
		},
	});
}

/** Whether the computer sleeps or its screen is dark or locked. Only a Mac says so. */
export const listenAway = (listener: (isAway: boolean) => void) =>
	getCurrentWebview().listen<boolean>("away", ({ payload }) =>
		listener(payload),
	);

/** Whether the store of the system has handed over the key. Without it there is no Runtime to attach to. */
export const hasKey = () => invoke<boolean>("has_key");

/** A new process, for what a new page cannot open again. */
export const restart = () => invoke<void>("restart");

/** Whether the extension in the browsers of this person may talk to the app. */
export const browsersConnected = () =>
	invoke<BrowserLink>("browsers_connected");

export const connectBrowsers = (args: ConnectBrowsersArgs) =>
	invoke<void>("connect_browsers", { ...args });

/** What a browser wants from the person now, if anything. */
export const browserQuestion = () =>
	invoke<BrowserQuestion | null>("browser_question");

/** The question has come, or it is over. */
export const listenBrowserAsks = (listener: () => void) =>
	getCurrentWebview().listen<null>("browser-asks", () => listener());

/** Rejects with a `BrowserRefusal`. */
export const answerBrowser = (answer: AnswerBrowserArgs) =>
	invoke<void>("answer_browser", { answer });

export const tellBrowsers = (args: TellBrowsersArgs) =>
	invoke<void>("tell_browsers", { ...args });

const RUNTIME = "plugin:client-runtime|";

export const runtimeAttach = () =>
	invoke<RuntimeBridgeAttachment>(`${RUNTIME}runtime_attach`);

/** Resolves as soon as the request is admitted. Its answer is a message. */
export const runtimeRequest = (args: RuntimeBridgeCallArgs) =>
	invoke<void>(`${RUNTIME}runtime_request`, { args });

/** The bytes of an upload, before its request. */
export const runtimeGiveFile = (
	{ connectionId, callId }: RuntimeBridgeCancelArgs,
	bytes: ArrayBuffer,
) =>
	invoke<void>(`${RUNTIME}runtime_give_file`, bytes, {
		headers: { "connection-id": connectionId, "call-id": callId },
	});

/** The bytes of a download, after its answer, once. */
export const runtimeTakeFile = (args: RuntimeBridgeCancelArgs) =>
	invoke<ArrayBuffer>(`${RUNTIME}runtime_take_file`, { args });

export const runtimeObserve = (args: RuntimeBridgeCallArgs) =>
	invoke<void>(`${RUNTIME}runtime_observe`, { args });

export const runtimeCancel = (args: RuntimeBridgeCancelArgs) =>
	invoke<void>(`${RUNTIME}runtime_cancel`, { args });

export const runtimeUnobserve = (args: RuntimeBridgeCancelArgs) =>
	invoke<void>(`${RUNTIME}runtime_unobserve`, { args });

export const runtimeDetach = (args: RuntimeBridgeConnectionArgs) =>
	invoke<void>(`${RUNTIME}runtime_detach`, { args });

export const listenRuntimeBridge = (
	eventName: string,
	listener: (message: RuntimeBridgeMessage) => void,
) =>
	getCurrentWebview().listen<RuntimeBridgeMessage>(eventName, ({ payload }) =>
		listener(payload),
	);
