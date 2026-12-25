fn main() {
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
        "restart",
        "save_file",
        "take_server_link",
        "tell_browsers",
    ]);
    let attributes = tauri_build::Attributes::new()
        .plugin("client-runtime", runtime)
        .app_manifest(app);
    tauri_build::try_build(attributes).expect("Tauri build metadata must be valid");
}
