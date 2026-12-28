fn main() {
    // The menu is available before the page loads. Include just its labels.
    for locale in ["en", "de"] {
        let path = format!("../../../packages/i18n/messages/{locale}.json");
        println!("cargo:rerun-if-changed={path}");
        let messages = std::fs::read(path).expect("read app messages");
        let messages: serde_json::Value = serde_json::from_slice(&messages).expect("app messages");
        for key in [
            "desktop_tray_show",
            "private_access_stop",
            "desktop_tray_quit",
            "backup_write_key",
            "backup_key",
            "backup_retry_move",
            "backup_retry_restore",
            "backup_recheck",
            "backup_replace_drive",
            "backup_retired",
            "backup_confirm_copy",
            "cancel",
            "backup_move_confirm",
            "backup_moved",
            "backup_move_claimed",
            "backup_move_failed",
            "backup_take_move",
            "backup_recover",
        ] {
            let label = messages[key].as_str().expect("tray label");
            println!("cargo:rustc-env={key}_{locale}={label}");
        }
    }
    println!("cargo:rerun-if-changed=src/native_host.rs");
    let runtime = tauri_build::InlinedPlugin::new()
        .commands(&[
            "runtime_attach",
            "runtime_request",
            "runtime_give_file",
            "runtime_take_file",
            "runtime_observe",
            "runtime_unobserve",
            "runtime_cancel",
            "runtime_detach",
        ])
        .default_permission(tauri_build::DefaultPermissionRule::AllowAllCommands);
    // Named here, a command works only for a window whose capability allows it.
    let app = tauri_build::AppManifest::new().commands(&[
        "answer_browser",
        "ask_server",
        "browser_question",
        "browsers_connected",
        "connect_browsers",
        "copy_to_clipboard",
        "has_key",
        "choose_backup_folder",
        "back_up_now",
        "move_server",
        "restore_backup",
        "abandon_local_setup",
        "resume_local_server",
        "start_private_access",
        "private_access_status",
        "request_private_networks",
        "stop_private_access",
        "outside_links",
        "set_outside_links",
        "restart",
        "save_file",
        "start_local_server",
        "take_server_link",
        "tell_browsers",
    ]);
    let attributes = tauri_build::Attributes::new()
        .plugin("client-runtime", runtime)
        .app_manifest(app);
    tauri_build::try_build(attributes).expect("Tauri build metadata must be valid");
}
