//! Closing the window keeps Desktop available to browsers. Quit still ends the entire app.
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Manager,
};

const TRAY: &str = "local-server";

pub(crate) fn available(app: &AppHandle) -> bool {
    app.tray_by_id(TRAY).is_some() && has_host()
}

#[cfg(not(target_os = "linux"))]
fn has_host() -> bool {
    true
}

/// GNOME can accept an indicator even when no panel will display it.
#[cfg(target_os = "linux")]
fn has_host() -> bool {
    use gtk::gio::{self, prelude::DBusProxyExt};
    let watcher = "org.kde.StatusNotifierWatcher";
    gio::DBusProxy::for_bus_sync(
        gio::BusType::Session,
        gio::DBusProxyFlags::DO_NOT_AUTO_START,
        None,
        watcher,
        "/StatusNotifierWatcher",
        watcher,
        gio::Cancellable::NONE,
    )
    .ok()
    .and_then(|proxy| proxy.cached_property("IsStatusNotifierHostRegistered"))
    .and_then(|value| value.get::<bool>())
    .unwrap_or(false)
}

pub(crate) fn install(app: &AppHandle) {
    if app.tray_by_id(TRAY).is_none() {
        if let Err(error) = build(app) {
            // Without a way back in, closing the last window should still quit.
            eprintln!("[tray] {error}");
        }
    }
}

fn build(app: &AppHandle) -> tauri::Result<()> {
    let (show, stop, quit) =
        if sys_locale::get_locale().is_some_and(|locale| locale.starts_with("de")) {
            (
                env!("desktop_tray_show_de"),
                env!("private_access_stop_de"),
                env!("desktop_tray_quit_de"),
            )
        } else {
            (
                env!("desktop_tray_show_en"),
                env!("private_access_stop_en"),
                env!("desktop_tray_quit_en"),
            )
        };
    let show = MenuItem::with_id(app, "tray-show", show, true, None::<&str>)?;
    let stop = MenuItem::with_id(app, "tray-stop-private-access", stop, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "tray-quit", quit, true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &stop, &quit])?;
    let icon = app.default_window_icon().expect("the app has an icon");
    TrayIconBuilder::with_id(TRAY)
        .icon(icon.clone())
        .tooltip("Bittery")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "tray-show" => crate::show_window(app),
            "tray-stop-private-access" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Some(server) = app.try_state::<crate::local_server::LocalServer>() {
                        if let Ok(controller) = server.controller().await {
                            let _ = controller.off().await;
                        }
                    }
                });
            }
            "tray-quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}
