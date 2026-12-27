//! Native pickers are the only source of paths. No key, path or executable comes from an address.
use super::*;
use crate::tauri_api::{BackupAccountArgs, ConfirmBackupArgs, RestoreBackupArgs};
use bittery_client_core::{AccountId, RequestCancellation, RuntimeRequest};
use bittery_server::{desktop_restore, finish_move, new_backup_key, BackupControl};
use tauri::WebviewWindow;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
use zeroize::Zeroizing;

#[derive(Default)]
pub(crate) struct Setup(Mutex<Option<(PathBuf, bittery_server::BackupConfirmation)>>);

macro_rules! message {
    ($name:literal) => {
        if sys_locale::get_locale().is_some_and(|locale| locale.starts_with("de")) {
            env!(concat!($name, "_de"))
        } else {
            env!(concat!($name, "_en"))
        }
    };
}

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
    pub(super) async fn backups(&self) -> Result<BackupControl, ()> {
        self.running
            .lock()
            .await
            .as_ref()
            .map(|running| running.backups.clone())
            .ok_or(())
    }

    pub(super) async fn retire(&self, runtime: &NativeRuntime) -> Result<PathBuf, ()> {
        if !runtime.core().close_for_server_move().await {
            return Err(());
        }
        self.stop().await;
        finish_move(self.folder.clone(), self.bin.clone())
            .await
            .map_err(|_| ())
    }
}

#[tauri::command]
pub(crate) async fn choose_backup_folder(
    window: WebviewWindow,
    runtime: State<'_, Arc<NativeRuntime>>,
    setup: State<'_, Setup>,
    args: BackupAccountArgs,
) -> Result<bool, ()> {
    admin(&runtime, args.account_id).await?;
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
    let proof = bittery_server::BackupConfirmation::new(&key);
    let shown = window
        .dialog()
        .message(format!(
            "{}\n\n{}",
            message!("backup_write_key"),
            key.as_str()
        ))
        .parent(&window)
        .buttons(MessageDialogButtons::OkCancel)
        .blocking_show();
    *setup.0.lock().await = shown.then_some((folder, proof));
    Ok(shown)
}

#[tauri::command]
pub(crate) async fn confirm_backup(
    server: State<'_, LocalServer>,
    runtime: State<'_, Arc<NativeRuntime>>,
    setup: State<'_, Setup>,
    args: ConfirmBackupArgs,
) -> Result<(), ()> {
    let key = Zeroizing::new(args.key);
    admin(&runtime, args.account_id).await?;
    let (path, proof) = setup.0.lock().await.take().ok_or(())?;
    if !proof.matches(&key) {
        return Err(());
    }
    server
        .backups()
        .await?
        .configure(&path, &key)
        .await
        .map(|_| ())
        .map_err(|_| ())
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
    admin(&runtime, args.account_id).await?;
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
    let result = server.retire(&runtime).await;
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
pub(super) async fn resume_move(server: &LocalServer, window: &WebviewWindow) -> bool {
    if !bittery_server::move_pending(&server.folder) {
        return false;
    }
    let result = finish_move(server.folder.clone(), server.bin.clone())
        .await
        .map_err(|_| ());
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
    let key = Zeroizing::new(args.key);
    if runtime.core().has_local_account() {
        return Err(());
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
    let folder = server.folder.clone();
    let bin = server.bin.clone();
    tokio::task::spawn_blocking(move || desktop_restore(folder, bin, &file, &key, args.moving))
        .await
        .map_err(|_| ())?
        .map_err(|_| ())?;
    server.start().await.map(Some)
}
