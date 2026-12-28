//! The Tauri command surface, as TypeScript sees it.
//!
//! Tauri has no codegen for `invoke`, so before this module the desktop
//! frontend called every command through a bare string literal with an untyped
//! payload. Each command's argument object and non-primitive result is declared
//! here once and ts-rs writes the TypeScript into
//! `apps/desktop/src/generated/tauri-commands.ts`, which
//! `apps/desktop/src/lib/native.ts` wraps into one typed function per
//! command. Nothing else may name a command string.
//!
//! **Argument names are the one thing a generator cannot see.** Tauri derives
//! them from the command function's parameters (camelCasing `account_id` into
//! `accountId`), and nothing links those parameters to the types below on their
//! own. So every command builds its argument struct with field-init shorthand,
//! which makes a renamed parameter a compile error rather than a runtime
//! `invalid args` from the other side of the bridge.
//!
//! `export_to` is relative to ts-rs's default export directory,
//! `<crate root>/bindings`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A renderer attachment identifies callers, never a Runtime owner.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/generated/tauri-commands.ts")]
pub struct RuntimeBridgeAttachment {
    pub connection_id: String,
    pub event_name: String,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/generated/tauri-commands.ts")]
pub struct RuntimeBridgeConnectionArgs {
    pub connection_id: String,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/generated/tauri-commands.ts")]
pub struct RuntimeBridgeCallArgs {
    pub connection_id: String,
    pub call_id: String,
    pub payload_json: String,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/generated/tauri-commands.ts")]
pub struct RuntimeBridgeCancelArgs {
    pub connection_id: String,
    pub call_id: String,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/generated/tauri-commands.ts")]
pub struct RuntimeBridgeMessage {
    pub connection_id: String,
    pub call_id: String,
    pub payload_json: String,
    pub kind: RuntimeBridgeMessageKind,
    /// A file came with the answer and waits for `runtime_take_file`.
    pub has_file: bool,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/generated/tauri-commands.ts")]
pub enum RuntimeBridgeMessageKind {
    Projection,
    Response,
}

/// `copy_to_clipboard(text, isSecret)`
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/generated/tauri-commands.ts")]
pub struct CopyToClipboardArgs {
    pub text: String,
    /// A secret is marked for the system and cleared after 30 seconds and when the app quits.
    pub is_secret: bool,
}

/// A Server that a link names. Nothing was sent to it.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/generated/tauri-commands.ts")]
pub struct ServerLink {
    /// The whole address, as Core writes it.
    pub address: String,
    /// What the person has to recognise, in ASCII, so that no letter can look like another one.
    pub host: String,
}

/// `ask_server(question)`
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/generated/tauri-commands.ts")]
pub struct AskServerArgs {
    /// With the secret part, if the page has it.
    pub server_url: String,
    /// Asks as somebody who does not know the secret part, to see whether that opens anything.
    pub as_stranger: bool,
    /// The person has allowed plain HTTP to another computer.
    pub insecure_transport_confirmed: bool,
    pub method: String,
    pub path: String,
    pub body: Option<String>,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/generated/tauri-commands.ts")]
pub struct ServerAnswer {
    pub status: u16,
    pub content_type: String,
    pub body: String,
}

/// Whether the extension in the browsers of this person may talk to the app.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/generated/tauri-commands.ts")]
pub enum BrowserLink {
    On,
    Off,
    /// The app does not lie in a place where a browser finds it again.
    NotInstalled,
}

/// `connect_browsers(isOn)`
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/generated/tauri-commands.ts")]
pub struct ConnectBrowsersArgs {
    pub is_on: bool,
}

/// One browser asks for approval or for verification of a Passkey choice.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/generated/tauri-commands.ts")]
pub struct BrowserQuestion {
    pub id: String,
    /// `None` for one that nobody knows.
    pub browser: Option<String>,
    /// Two have asked at once, and neither has got anything. A "no" says that somebody has read that.
    pub two_asked: bool,
    pub passkey: Option<BrowserVerification>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/generated/tauri-commands.ts")]
pub struct BrowserVerification {
    pub account_id: String,
    pub origin: String,
    pub creating: bool,
}

/// `answer_browser(answer)`. Without a password and without a message for the finger it is a "no".
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/generated/tauri-commands.ts")]
pub struct AnswerBrowserArgs {
    pub id: String,
    /// Those that the person sees in the question. The password is the one of the first.
    pub account_ids: Vec<String>,
    pub master_password: Option<String>,
    pub prompt_message: Option<String>,
}

/// Why a "yes" did not count.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/generated/tauri-commands.ts")]
pub enum BrowserRefusal {
    /// The browser does not wait any more.
    Over,
    WrongPassword,
    TooManyTries,
    Cancelled,
    /// The master password is needed.
    NoFinger,
    Failed,
}

/// `tell_browsers(colors, promptMessage)`
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/generated/tauri-commands.ts")]
pub struct TellBrowsersArgs {
    #[ts(type = "\"light\" | \"dark\" | \"system\"")]
    pub colors: bittery_client_core::AppColors,
    /// What the system says when somebody in a browser wants to unlock with a finger.
    pub prompt_message: String,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/generated/tauri-commands.ts")]
pub struct PrivateNetwork {
    pub wifi: bool,
    pub id: String,
    pub name: String,
    pub origin: String,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/generated/tauri-commands.ts")]
pub struct PrivateAccessStatus {
    pub enabled: bool,
    pub networks: Vec<PrivateNetwork>,
    pub addresses: Vec<String>,
}

#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/generated/tauri-commands.ts")]
pub struct StartPrivateAccessArgs {
    pub network_id: String,
}

#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/generated/tauri-commands.ts")]
pub struct PrivateAccessStatusArgs {
    pub scan: bool,
}

#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, export_to = "../../src/generated/tauri-commands.ts")]
pub struct BackupAccountArgs {
    pub account_id: String,
}

#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export, export_to = "../../src/generated/tauri-commands.ts")]
pub struct RestoreBackupArgs {
    pub moving: bool,
}

#[cfg(test)]
#[test]
fn the_renderer_cannot_send_a_backup_key() {
    assert!(serde_json::from_str::<RestoreBackupArgs>(r#"{"moving":false}"#).is_ok());
    assert!(
        serde_json::from_str::<RestoreBackupArgs>(r#"{"moving":false,"key":"secret"}"#).is_err()
    );
    assert!(
        serde_json::from_str::<BackupAccountArgs>(r#"{"accountId":"a","key":"secret"}"#).is_err()
    );
}

#[derive(Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/generated/tauri-commands.ts")]
pub struct OutsideLinks {
    pub url: Option<String>,
    pub listening: bool,
}

#[derive(Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/generated/tauri-commands.ts")]
pub struct SetOutsideLinksArgs {
    pub account_id: String,
    pub master_password: Option<String>,
    pub url: Option<String>,
}
