//! Copies for the renderer, and takes a secret off the clipboard again.
//!
//! The renderer says what is a secret. A secret carries the mark that keeps it out of the history
//! and the sync of the system, and is gone after 30 seconds or when the app quits. Bittery never
//! reads the clipboard: the number of changes tells whether somebody has copied something since.

use std::{sync::Mutex, time::Duration};

use bittery_client_core::elapsed_ms;
use tauri::{AppHandle, Manager, Runtime, WebviewWindow};

use crate::tauri_api::CopyToClipboardArgs;

#[cfg_attr(target_os = "macos", path = "clipboard/macos.rs")]
#[cfg_attr(target_os = "windows", path = "clipboard/windows.rs")]
#[cfg_attr(target_os = "linux", path = "clipboard/linux.rs")]
mod system;

use system::Clipboard;

const CLEAR_AFTER: Duration = Duration::from_secs(30);

/// The secret that Bittery copied last, and the number of changes right after it.
#[derive(Clone)]
struct CopiedSecret {
    clipboard: Clipboard,
    change: i64,
}

impl CopiedSecret {
    fn clear(&self) {
        self.clipboard.clear(self.change);
    }
}

#[derive(Default)]
pub(crate) struct LastSecret(Mutex<Option<CopiedSecret>>);

/// Not `async`, so Tauri runs it on the main thread, where GTK needs it.
#[tauri::command]
pub(crate) fn copy_to_clipboard(
    window: WebviewWindow,
    text: String,
    is_secret: bool,
) -> Result<(), String> {
    let args = CopyToClipboardArgs { text, is_secret };
    let clipboard = Clipboard::general(&window)?;
    copy(window.app_handle(), clipboard, args, CLEAR_AFTER)
}

fn copy<R: Runtime>(
    app: &AppHandle<R>,
    clipboard: Clipboard,
    args: CopyToClipboardArgs,
    clear_after: Duration,
) -> Result<(), String> {
    let change = clipboard.write(&args.text, args.is_secret)?;
    let secret = args.is_secret.then_some(CopiedSecret { clipboard, change });
    if let Some(secret) = secret.clone() {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            until_passed(clear_after).await;
            // It fails only when the app is quitting, and that clears too.
            let _ = app.run_on_main_thread(move || secret.clear());
        });
    }
    *app.state::<LastSecret>().0.lock().unwrap() = secret;
    Ok(())
}

/// Also while the computer sleeps. The timer stands still then, so it is asked every second.
async fn until_passed(time: Duration) {
    let begin = elapsed_ms();
    let passed = || Duration::from_millis(elapsed_ms().saturating_sub(begin));
    while let Some(left) = time.checked_sub(passed()).filter(|left| !left.is_zero()) {
        tokio::time::sleep(left.min(Duration::from_secs(1))).await;
    }
}

pub(crate) fn clear_on_quit<R: Runtime>(app: &AppHandle<R>) {
    if let Some(secret) = &*app.state::<LastSecret>().0.lock().unwrap() {
        secret.clear();
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use tauri::test::{mock_app, MockRuntime};

    const WAIT: Duration = Duration::from_millis(50);

    fn app() -> tauri::App<MockRuntime> {
        let app = mock_app();
        app.manage(LastSecret::default());
        app
    }

    fn copy_as(app: &tauri::App<MockRuntime>, clipboard: &Clipboard, text: &str, is_secret: bool) {
        copy_for(app, clipboard, text, is_secret, WAIT);
    }

    fn copy_for(
        app: &tauri::App<MockRuntime>,
        clipboard: &Clipboard,
        text: &str,
        is_secret: bool,
        clear_after: Duration,
    ) {
        let args = CopyToClipboardArgs {
            text: text.into(),
            is_secret,
        };
        copy(app.handle(), clipboard.clone(), args, clear_after).unwrap();
    }

    #[test]
    fn a_secret_is_marked_and_gone_after_the_time() {
        let (app, clipboard) = (app(), Clipboard::for_test());
        copy_for(&app, &clipboard, "correct horse", true, CLEAR_AFTER);
        assert_eq!(clipboard.text().as_deref(), Some("correct horse"));
        assert!(clipboard.is_concealed());

        copy_as(&app, &clipboard, "correct horse", true);
        // A busy computer may take longer, so this waits for the end and not for a time.
        let given_up = std::time::Instant::now() + Duration::from_secs(10);
        while clipboard.text().is_some() && std::time::Instant::now() < given_up {
            std::thread::sleep(WAIT);
        }
        assert_eq!(clipboard.text(), None);
    }

    #[test]
    fn what_is_no_secret_has_no_mark_and_stays() {
        let (app, clipboard) = (app(), Clipboard::for_test());
        copy_as(&app, &clipboard, "correct horse", true);
        copy_as(&app, &clipboard, "alice@example.com", false);
        assert!(!clipboard.is_concealed());

        std::thread::sleep(WAIT * 4);
        clear_on_quit(app.handle());
        assert_eq!(clipboard.text().as_deref(), Some("alice@example.com"));
    }

    #[test]
    fn what_another_app_copied_in_between_stays() {
        let (app, clipboard) = (app(), Clipboard::for_test());
        copy_as(&app, &clipboard, "correct horse", true);
        clipboard.copy_from_another_app("a note");

        std::thread::sleep(WAIT * 4);
        clear_on_quit(app.handle());
        assert_eq!(clipboard.text().as_deref(), Some("a note"));
    }

    #[test]
    fn a_secret_does_not_outlive_the_app() {
        let (app, clipboard) = (app(), Clipboard::for_test());
        copy_as(&app, &clipboard, "correct horse", true);
        clear_on_quit(app.handle());
        assert_eq!(clipboard.text(), None);
    }
}
