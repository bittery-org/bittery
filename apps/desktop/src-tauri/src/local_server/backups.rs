//! Native pickers are the only source of paths. No key, path or executable comes from an address.
use super::*;
use crate::tauri_api::{BackupAccountArgs, RestoreBackupArgs};
use bittery_client_core::{AccountId, RequestCancellation, RuntimeRequest};
use bittery_server::{desktop_restore, finish_move, new_backup_key, BackupControl};
use tauri::WebviewWindow;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};

macro_rules! message {
    ($name:literal) => {
        if sys_locale::get_locale().is_some_and(|locale| locale.starts_with("de")) {
            env!(concat!($name, "_de"))
        } else {
            env!(concat!($name, "_en"))
        }
    };
}

mod paper;

async fn admin(runtime: &NativeRuntime, id: String) -> Result<(), ()> {
    let account_id = AccountId::from(id);
    if !runtime.core().is_local_account(&account_id) {
        return Err(());
    }
    runtime
        .core()
        .request(
            RuntimeRequest::ReadBackupStatus { account_id },
            RequestCancellation::new(),
        )
        .await
        .map_err(|_| ())?;
    Ok(())
}

impl LocalServer {
    pub(super) async fn restore(
        &self,
        runtime: &NativeRuntime,
        file: PathBuf,
        key: zeroize::Zeroizing<String>,
        moving: bool,
    ) -> Result<String, ()> {
        // A signed-out person can still have a running, locked Server. This is
        // reached only after the native picker and explicit replacement warning.
        self.end().await;
        desktop_restore(self.folder.clone(), self.bin.clone(), file, key, moving)
            .await
            .map_err(|_| ())?;
        self.start_for_setup(runtime).await
    }

    pub(super) async fn backups(&self) -> Result<BackupControl, ()> {
        self.running
            .lock()
            .await
            .as_ref()
            .map(|running| running.backups.clone())
            .ok_or(())
    }

    pub(super) async fn retire(
        &self,
        runtime: &NativeRuntime,
        id: String,
        key: &str,
    ) -> Result<PathBuf, ()> {
        // The native prompts can stay open across Lock or a change of administrator.
        admin(runtime, id).await?;
        self.backups().await?.check_move_key(key).map_err(|_| ())?;
        if runtime.core().pending_local_changes() != Some(0) {
            return Err(());
        }
        let drained = runtime.core().close_for_server_move().await;
        self.stop().await;
        if !drained {
            return Err(());
        }
        finish_move(self.folder.clone(), self.bin.clone(), key, None)
            .await
            .map_err(|_| ())
    }
}

#[tauri::command]
pub(crate) async fn choose_backup_folder(
    window: WebviewWindow,
    runtime: State<'_, Arc<NativeRuntime>>,
    server: State<'_, LocalServer>,
    args: BackupAccountArgs,
) -> Result<bool, ()> {
    admin(&runtime, args.account_id.clone()).await?;
    let Some(path) = window
        .dialog()
        .file()
        .set_parent(&window)
        .blocking_pick_folder()
    else {
        return Ok(false);
    };
    let folder = path.into_path().map_err(|_| ())?;
    let key = new_backup_key();
    loop {
        if !window
            .dialog()
            .message(format!(
                "{}\n\n{}",
                message!("backup_write_key"),
                key.as_str()
            ))
            .parent(&window)
            .buttons(MessageDialogButtons::OkCancel)
            .blocking_show()
        {
            return Ok(false);
        }
        let Some(confirmation) = paper::ask(&window, message!("backup_confirm_copy")).await? else {
            return Ok(false);
        };
        if confirmation.trim() == key.as_str() {
            break;
        }
        if !window
            .dialog()
            .message(message!("backup_recheck"))
            .parent(&window)
            .buttons(MessageDialogButtons::OkCancel)
            .blocking_show()
        {
            return Ok(false);
        }
        admin(&runtime, args.account_id.clone()).await?;
    }
    admin(&runtime, args.account_id).await?;
    server
        .backups()
        .await?
        .configure(&folder, &key)
        .await
        .map_err(|_| ())?;
    Ok(true)
}

#[tauri::command]
pub(crate) async fn back_up_now(
    server: State<'_, LocalServer>,
    runtime: State<'_, Arc<NativeRuntime>>,
    args: BackupAccountArgs,
) -> Result<(), ()> {
    admin(&runtime, args.account_id).await?;
    server
        .backups()
        .await?
        .save()
        .await
        .map(|_| ())
        .map_err(|_| ())
}

#[tauri::command]
pub(crate) async fn move_server(
    window: WebviewWindow,
    server: State<'_, LocalServer>,
    runtime: State<'_, Arc<NativeRuntime>>,
    args: BackupAccountArgs,
) -> Result<(), ()> {
    admin(&runtime, args.account_id.clone()).await?;
    if runtime.core().pending_local_changes() != Some(0) {
        return Err(());
    }
    if !window
        .dialog()
        .message(message!("backup_move_confirm"))
        .parent(&window)
        .buttons(MessageDialogButtons::OkCancel)
        .blocking_show()
    {
        return Ok(());
    }
    let Some(key) = paper::ask(&window, message!("backup_key")).await? else {
        return Ok(());
    };
    let result = server.retire(&runtime, args.account_id, &key).await;
    if result.is_err() && !*server.quitting.borrow() {
        return Err(());
    }
    show_result(&window, result);
    window.app_handle().exit(0);
    Ok(())
}

fn show_result(window: &WebviewWindow, result: Result<PathBuf, ()>) {
    let text = match result {
        Ok(file) if file.extension().is_some_and(|ext| ext == "used") => {
            message!("backup_move_claimed").to_owned()
        }
        Ok(file) => format!("{}\n\n{}", message!("backup_moved"), file.display()),
        Err(()) => message!("backup_move_failed").to_owned(),
    };
    window.dialog().message(text).parent(window).blocking_show();
}

/// An interrupted copy is still a retired Server. Finish the same export without reopening it.
pub(super) async fn resume_move(
    server: &LocalServer,
    runtime: &NativeRuntime,
    window: &WebviewWindow,
) -> bool {
    if !bittery_server::move_pending(&server.folder) {
        if bittery_server::is_retired(&server.folder) && runtime.core().needs_move_reminder() {
            window
                .dialog()
                .message(message!("backup_retired"))
                .parent(window)
                .blocking_show();
            return true;
        }
        return false;
    }
    let Ok(Some(key)) = paper::ask(window, message!("backup_retry_move")).await else {
        return true;
    };
    let mut result = finish_move(server.folder.clone(), server.bin.clone(), &key, None)
        .await
        .map_err(|_| ());
    if result.is_err()
        && window
            .dialog()
            .message(message!("backup_replace_drive"))
            .parent(window)
            .buttons(MessageDialogButtons::OkCancel)
            .blocking_show()
    {
        if let Some(path) = window
            .dialog()
            .file()
            .set_parent(window)
            .blocking_pick_folder()
            .and_then(|path| path.into_path().ok())
        {
            result = finish_move(server.folder.clone(), server.bin.clone(), &key, Some(&path))
                .await
                .map_err(|_| ());
        }
    }
    show_result(window, result);
    true
}

#[tauri::command]
pub(crate) async fn restore_backup(
    window: WebviewWindow,
    server: State<'_, LocalServer>,
    runtime: State<'_, Arc<NativeRuntime>>,
    args: RestoreBackupArgs,
) -> Result<Option<String>, ()> {
    if runtime.core().has_local_account() {
        return Err(());
    }
    // A previous attempt has already verified the file and may have consumed
    // the move. Never ask for a second copy, or replace its staging directory.
    if server.folder.join("restore").try_exists().map_err(|_| ())? {
        return if window
            .dialog()
            .message(message!("backup_retry_restore"))
            .parent(&window)
            .buttons(MessageDialogButtons::OkCancel)
            .blocking_show()
        {
            server.start_for_setup(&runtime).await.map(Some)
        } else {
            Ok(None)
        };
    }
    let Some(file) = window
        .dialog()
        .file()
        .set_parent(&window)
        .add_filter("Bittery", &["bittery"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let file = file.into_path().map_err(|_| ())?;
    let warning = if args.moving {
        message!("backup_take_move")
    } else {
        message!("backup_recover")
    };
    if !window
        .dialog()
        .message(warning)
        .parent(&window)
        .buttons(MessageDialogButtons::OkCancel)
        .blocking_show()
    {
        return Ok(None);
    }
    let Some(key) = paper::ask(&window, message!("backup_key")).await? else {
        return Ok(None);
    };
    if runtime.core().has_local_account() {
        return Err(());
    }
    server
        .restore(&runtime, file, key, args.moving)
        .await
        .map(Some)
}
