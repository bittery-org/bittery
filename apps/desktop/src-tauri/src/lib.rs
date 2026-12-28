//! The Desktop app: one window with the pages of `packages/app`, and the shared Runtime behind it.

mod ask_server;
#[cfg(target_os = "macos")]
mod away;
mod browsers;
mod clipboard;
mod keychain;
mod local_server;
mod picture;
mod private_access;
mod runtime_host;
mod save_file;
mod server_link;
mod share_links;
mod tauri_api;
mod tray;

use bittery_client_core::AppColors;
use bittery_client_native::{NativeHttpClient, NativeRuntime};
use local_server::LocalServer;
use std::{sync::Arc, time::Duration};
use tauri::{webview::NewWindowResponse, App, Manager, WebviewWindowBuilder};
use tauri_plugin_deep_link::DeepLinkExt;
use tauri_plugin_opener::OpenerExt;

type Browsers = browsers::Browsers<tauri::Wry>;

/// Longer than Core needs to store what it is working on, and shorter than anybody waits for an app.
const SHUTDOWN: Duration = Duration::from_secs(5);

pub fn run() {
    let builder = tauri::Builder::default();
    // Before everything else, so that a second start never opens the databases of the first one.
    #[cfg(any(windows, target_os = "linux"))]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| {
        // A link starts the app once more. The plugin hands it to the one that runs already.
        show_window(app);
    }));
    builder
        .plugin(tauri_plugin_deep_link::init())
        .manage(server_link::WaitingLink::default())
        .plugin(opener())
        .plugin(tauri_plugin_dialog::init())
        .register_asynchronous_uri_scheme_protocol("bittery-picture", picture::serve)
        .invoke_handler(tauri::generate_handler![
            answer_browser,
            ask_server::ask_server,
            browser_question,
            browsers_connected,
            clipboard::copy_to_clipboard,
            connect_browsers,
            has_key,
            local_server::backups::choose_backup_folder,
            local_server::backups::back_up_now,
            local_server::backups::move_server,
            local_server::backups::restore_backup,
            local_server::abandon_local_setup,
            local_server::resume_local_server,
            local_server::start_local_server,
            private_access::start_private_access,
            private_access::private_access_status,
            private_access::request_private_networks,
            private_access::stop_private_access,
            save_file::save_file,
            server_link::take_server_link,
            share_links::outside_links,
            share_links::set_outside_links,
            restart,
            tell_browsers,
        ])
        .manage(clipboard::LastSecret::default())
        .setup(|app| {
            let key = keychain::device_key(&app.config().identifier);
            match tauri::async_runtime::block_on(key) {
                Ok(key) => start_runtime(app, key)?,
                // The page says so. Everything stored is still there.
                Err(error) => eprintln!("[keychain] {error}"),
            }
            // Only now, so that a page never asks for a Runtime that is not there yet.
            open_window(app.handle())?;
            let handle = app.handle().clone();
            app.deep_link()
                .on_open_url(move |event| server_link::receive(&handle, &event.urls()));
            // The one that started the app.
            if let Ok(Some(urls)) = app.deep_link().get_current() {
                server_link::receive(app.handle(), &urls);
            }
            #[cfg(target_os = "macos")]
            away::watch(app.handle());
            Ok(())
        })
        .on_window_event(|window, event| {
            // Already here, because on Linux it needs the window and its focus.
            if let tauri::WindowEvent::CloseRequested { .. } = event {
                clipboard::clear_on_quit(window.app_handle());
            }
        })
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|app, event| match event {
            #[cfg(target_os = "macos")]
            tauri::RunEvent::Reopen { .. } => show_window(app),
            // The last window was destroyed. Its renderer and pending requests are gone.
            // A real Quit has an exit code, including Quit from the tray.
            tauri::RunEvent::ExitRequested {
                code: None, api, ..
            } if tray::available(app) => {
                if let Some(runtime) = app.try_state::<Arc<NativeRuntime>>() {
                    let browsers = app.try_state::<Arc<Browsers>>();
                    let enabled = browsers.is_some_and(|browsers| browsers.window_closed());
                    let result = tauri::async_runtime::block_on(async {
                        if enabled {
                            runtime.core().close_desktop_window().await
                        } else {
                            runtime.core().lock_everything().await
                        }
                    });
                    if result.is_ok() {
                        api.prevent_exit();
                    }
                }
            }
            tauri::RunEvent::Exit => {
                clipboard::clear_on_quit(app);
                close_runtime(app);
                if let Some(server) = app.try_state::<LocalServer>() {
                    tauri::async_runtime::block_on(server.stop());
                }
            }
            _ => {}
        });
}

fn start_runtime(app: &App, key: keychain::DeviceKey) -> Result<(), Box<dyn std::error::Error>> {
    let client = NativeHttpClient::new().map_err(|error| error.message)?;
    let server = LocalServer::for_app(app.handle(), client.clone())?;
    app.manage(ask_server::PublicClient(client.clone()));
    let runtime = tauri::async_runtime::block_on(runtime_host::open(app.handle(), key, client))?;
    server.guard_retired(&runtime);
    app.manage(server);
    app.manage(runtime.clone());
    if runtime.startup_error().is_none() {
        app.manage(Browsers::start(app.handle(), runtime.core().clone())?);
        // An existing Server needs the same way back to Desktop as an embedded one.
        tray::install(app.handle());
    }
    app.handle().plugin(runtime_host::plugin(runtime))?;
    Ok(())
}

fn open_window<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> tauri::Result<()> {
    let config = &app.config().app.windows[0];
    let handle = app.clone();
    let development = runtime_host::development_url(&handle);
    WebviewWindowBuilder::from_config(app, config)?
        // Nothing but the app itself ever loads in its window. A link opens in the browser.
        .on_navigation(move |url| runtime_host::is_app_url(url, development.as_ref()))
        .on_new_window(move |url, _| {
            open_in_browser(&handle, &url);
            NewWindowResponse::Deny
        })
        .build()?;
    Ok(())
}

/// By itself the plugin takes every click on a link, before `open_in_browser` can look at the address.
fn opener<R: tauri::Runtime>() -> impl tauri::plugin::Plugin<R> {
    tauri_plugin_opener::Builder::new()
        .open_js_links_on_click(false)
        .build()
}

/// Somebody has started Bittery once more, or comes from the browser, and expects to see it.
fn show_window<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(window) = handle.get_webview_window("main") {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
        } else if handle.try_state::<LocalServer>().is_some() {
            if let Err(error) = open_window(&handle) {
                eprintln!("[window] {error}");
            }
        }
    });
}

/// The address can be one that somebody saved with an Item, so it must not start anything else.
fn open_in_browser<R: tauri::Runtime>(app: &tauri::AppHandle<R>, url: &tauri::Url) {
    if matches!(url.scheme(), "https" | "http" | "mailto") {
        let _ = app.opener().open_url(url.as_str(), None::<&str>);
    }
}

/// Without the key from the store of the system there is no Runtime, and the page asks for nothing else.
#[tauri::command]
fn has_key(app: tauri::AppHandle) -> bool {
    app.try_state::<Arc<NativeRuntime>>().is_some()
}

/// After "Reset local data", because only a new process opens the new databases.
#[tauri::command]
fn restart(app: tauri::AppHandle) {
    app.request_restart();
}

/// Without its storage the app has no connection to a browser either.
#[tauri::command]
fn browsers_connected(app: tauri::AppHandle) -> tauri_api::BrowserLink {
    let browsers = app.try_state::<Arc<Browsers>>();
    browsers.map_or(tauri_api::BrowserLink::Off, |browsers| browsers.link())
}

#[tauri::command]
async fn connect_browsers(
    browsers: tauri::State<'_, Arc<Browsers>>,
    is_on: bool,
) -> Result<(), String> {
    let _shape = tauri_api::ConnectBrowsersArgs { is_on };
    let turned = browsers.turn(is_on).await;
    turned.map_err(|error| error.to_string())
}

#[tauri::command]
fn browser_question(app: tauri::AppHandle) -> Option<tauri_api::BrowserQuestion> {
    app.try_state::<Arc<Browsers>>()?.question()
}

#[tauri::command]
async fn answer_browser(
    browsers: tauri::State<'_, Arc<Browsers>>,
    answer: tauri_api::AnswerBrowserArgs,
) -> Result<(), tauri_api::BrowserRefusal> {
    browsers.answer(answer).await
}

#[tauri::command]
fn tell_browsers(app: tauri::AppHandle, colors: AppColors, prompt_message: String) {
    let told = tauri_api::TellBrowsersArgs {
        colors,
        prompt_message,
    };
    if let Some(browsers) = app.try_state::<Arc<Browsers>>() {
        browsers.tell(told.colors, told.prompt_message);
    }
}

fn close_runtime(app: &tauri::AppHandle) {
    let Some(runtime) = app.try_state::<Arc<NativeRuntime>>() else {
        return;
    };
    let closed = async { tokio::time::timeout(SHUTDOWN, runtime.shutdown()).await };
    match tauri::async_runtime::block_on(closed) {
        Ok(Ok(())) => {}
        Ok(Err(error)) => eprintln!("[runtime] closing failed: {:?}", error.code),
        Err(_) => eprintln!("[runtime] closing took too long"),
    }
}

#[cfg(test)]
mod tests {
    use tauri::plugin::Plugin;

    #[test]
    fn no_script_takes_a_click_on_a_link_away_from_the_window() {
        let opener = super::opener::<tauri::test::MockRuntime>();
        assert!(opener.initialization_script_2().is_none());
    }
}

#[cfg(test)]
#[path = "tauri_family_tests.rs"]
mod tauri_family_tests;
