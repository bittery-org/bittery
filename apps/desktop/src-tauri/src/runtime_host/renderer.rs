//! The bridge between the page and the Runtime. Only the page of the app itself gets through.

use super::{connection::RuntimeConnection, native};
use crate::tauri_api::{
    RuntimeBridgeAttachment, RuntimeBridgeCallArgs, RuntimeBridgeCancelArgs,
    RuntimeBridgeConnectionArgs, RuntimeBridgeMessage, RuntimeBridgeMessageKind,
};
use bittery_client_core::{ObservationSink, RuntimeError, RuntimeErrorCode, RuntimeProjection};
use bittery_client_native::NativeRuntime;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use tauri::{
    ipc::{InvokeBody, Request, Response},
    Emitter, Manager, State, Webview,
};
use zeroize::Zeroizing;

struct Attached {
    descriptor: RuntimeBridgeAttachment,
    connection: Arc<RuntimeConnection>,
}

struct RendererBridge {
    owner: Arc<NativeRuntime>,
    callers: Mutex<HashMap<String, Attached>>,
}

impl RendererBridge {
    fn new(owner: Arc<NativeRuntime>) -> Self {
        Self {
            owner,
            callers: Mutex::new(HashMap::new()),
        }
    }

    fn attach(&self, caller: &str) -> RuntimeBridgeAttachment {
        let connection_id = bittery_crypto_core::generate_uuid();
        let descriptor = RuntimeBridgeAttachment {
            event_name: format!("runtime-message-{connection_id}"),
            connection_id,
        };
        let previous = self
            .callers
            .lock()
            .expect("Renderer registry poisoned")
            .insert(
                caller.into(),
                Attached {
                    descriptor: descriptor.clone(),
                    connection: Arc::new(native::connection(&self.owner)),
                },
            );
        if let Some(previous) = previous {
            previous.connection.close();
        }
        descriptor
    }

    fn connection(&self, caller: &str, id: &str) -> Result<Arc<RuntimeConnection>, RuntimeError> {
        self.callers
            .lock()
            .expect("Renderer registry poisoned")
            .get(caller)
            .filter(|entry| entry.descriptor.connection_id == id)
            .map(|entry| entry.connection.clone())
            .ok_or_else(|| failure(RuntimeErrorCode::RuntimeClosed))
    }

    fn detach(&self, caller: &str, id: &str) -> Result<(), RuntimeError> {
        let entry = {
            let mut callers = self.callers.lock().expect("Renderer registry poisoned");
            if !callers
                .get(caller)
                .is_some_and(|entry| entry.descriptor.connection_id == id)
            {
                return Err(failure(RuntimeErrorCode::RuntimeClosed));
            }
            callers.remove(caller)
        };
        if let Some(entry) = entry {
            entry.connection.close();
        }
        Ok(())
    }

    fn retire_caller(&self, caller: &str) {
        let entry = self
            .callers
            .lock()
            .expect("Renderer registry poisoned")
            .remove(caller);
        if let Some(entry) = entry {
            entry.connection.close();
        }
    }
}

fn failure(code: RuntimeErrorCode) -> RuntimeError {
    RuntimeError {
        code,
        message: "Desktop renderer attachment is unavailable".into(),
        team_page_problem: None,
    }
}

fn is_trusted_caller(label: &str, url: &tauri::Url, development_url: Option<&tauri::Url>) -> bool {
    label == "main" && is_app_url(url, development_url)
}

/// Whether this is a page that came with the app.
pub(crate) fn is_app_url(url: &tauri::Url, development_url: Option<&tauri::Url>) -> bool {
    if !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    let bundled = url.port().is_none()
        && matches!(
            (url.scheme(), url.host_str()),
            ("tauri", Some("localhost")) | ("http" | "https", Some("tauri.localhost"))
        );
    bundled || development_url.is_some_and(|allowed| url.origin() == allowed.origin())
}

/// Where Vite serves the page. A released app has no such address.
pub(crate) fn development_url<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Option<tauri::Url> {
    let url = app.config().build.dev_url.clone();
    url.filter(|_| cfg!(debug_assertions))
}

fn trusted_caller<R: tauri::Runtime>(webview: &Webview<R>) -> Result<String, RuntimeError> {
    let url = webview
        .url()
        .map_err(|_| failure(RuntimeErrorCode::AccessDenied))?;
    let development_url = development_url(webview.app_handle());
    if !is_trusted_caller(webview.label(), &url, development_url.as_ref()) {
        return Err(failure(RuntimeErrorCode::AccessDenied));
    }
    Ok(webview.label().into())
}

struct ProjectionDelivery<R: tauri::Runtime> {
    webview: Webview<R>,
    connection_id: String,
    observation_id: String,
}

impl<R: tauri::Runtime> ObservationSink for ProjectionDelivery<R> {
    fn publish(&self, projection: RuntimeProjection) {
        let Ok(projection_json) = serde_json::to_string(&projection) else {
            return;
        };
        let event = RuntimeBridgeMessage {
            connection_id: self.connection_id.clone(),
            call_id: self.observation_id.clone(),
            payload_json: projection_json,
            kind: RuntimeBridgeMessageKind::Projection,
            has_file: false,
        };
        // Never broadcast plaintext projections to other Webviews or the application event target.
        let _ = self.webview.emit_to(
            tauri::EventTarget::Webview {
                label: self.webview.label().into(),
            },
            &format!("runtime-message-{}", self.connection_id),
            event,
        );
    }

    /// Every frame has left for the renderer the moment it was published.
    fn retract(&self) {}
}

#[tauri::command]
fn runtime_attach<R: tauri::Runtime>(
    webview: Webview<R>,
    state: State<'_, RendererBridge>,
) -> Result<RuntimeBridgeAttachment, RuntimeError> {
    Ok(state.attach(&trusted_caller(&webview)?))
}

#[tauri::command]
fn runtime_request<R: tauri::Runtime>(
    webview: Webview<R>,
    state: State<'_, RendererBridge>,
    connection_id: String,
    call_id: String,
    payload_json: String,
) -> Result<(), RuntimeError> {
    let args = RuntimeBridgeCallArgs {
        connection_id,
        call_id,
        payload_json,
    };
    let connection = state.connection(&trusted_caller(&webview)?, &args.connection_id)?;
    let (id, event) = (
        args.call_id.clone(),
        format!("runtime-message-{}", args.connection_id),
    );
    let request = args.payload_json;
    let pending = connection.request(id, &request, move |payload_json, has_file| {
        let target = tauri::EventTarget::Webview {
            label: webview.label().into(),
        };
        let message = RuntimeBridgeMessage {
            connection_id: args.connection_id,
            call_id: args.call_id,
            payload_json,
            kind: RuntimeBridgeMessageKind::Response,
            has_file,
        };
        let _ = webview.emit_to(target, &event, message);
    })?;
    tauri::async_runtime::spawn(pending);
    Ok(())
}

/// The bytes of an upload, before its request. They are the body, so nobody turns them into text.
#[tauri::command]
fn runtime_give_file<R: tauri::Runtime>(
    webview: Webview<R>,
    state: State<'_, RendererBridge>,
    request: Request<'_>,
) -> Result<(), RuntimeError> {
    let header = |name| {
        let value = request.headers().get(name);
        value.and_then(|value| value.to_str().ok())
    };
    let (Some(connection_id), Some(call_id), InvokeBody::Raw(bytes)) =
        (header("connection-id"), header("call-id"), request.body())
    else {
        return Err(failure(RuntimeErrorCode::InvariantViolation));
    };
    state
        .connection(&trusted_caller(&webview)?, connection_id)?
        .give_file(call_id.into(), Zeroizing::new(bytes.clone()))
}

/// The bytes of a download, after its answer, once.
#[tauri::command]
fn runtime_take_file<R: tauri::Runtime>(
    webview: Webview<R>,
    state: State<'_, RendererBridge>,
    connection_id: String,
    call_id: String,
) -> Result<Response, RuntimeError> {
    let args = RuntimeBridgeCancelArgs {
        connection_id,
        call_id,
    };
    let connection = state.connection(&trusted_caller(&webview)?, &args.connection_id)?;
    let file = connection.take_file(&args.call_id);
    let mut file = file.ok_or_else(|| failure(RuntimeErrorCode::InvariantViolation))?;
    Ok(Response::new(std::mem::take(&mut *file)))
}

#[tauri::command]
fn runtime_observe<R: tauri::Runtime>(
    webview: Webview<R>,
    state: State<'_, RendererBridge>,
    connection_id: String,
    call_id: String,
    payload_json: String,
) -> Result<(), RuntimeError> {
    let args = RuntimeBridgeCallArgs {
        connection_id,
        call_id,
        payload_json,
    };
    let connection = state.connection(&trusted_caller(&webview)?, &args.connection_id)?;
    connection.observe(
        args.call_id.clone(),
        &args.payload_json,
        Arc::new(ProjectionDelivery {
            webview,
            connection_id: args.connection_id,
            observation_id: args.call_id,
        }),
    )
}

#[tauri::command]
fn runtime_unobserve<R: tauri::Runtime>(
    webview: Webview<R>,
    state: State<'_, RendererBridge>,
    connection_id: String,
    call_id: String,
) -> Result<(), RuntimeError> {
    let args = RuntimeBridgeCancelArgs {
        connection_id,
        call_id,
    };
    state
        .connection(&trusted_caller(&webview)?, &args.connection_id)?
        .unobserve(&args.call_id);
    Ok(())
}

#[tauri::command]
fn runtime_cancel<R: tauri::Runtime>(
    webview: Webview<R>,
    state: State<'_, RendererBridge>,
    connection_id: String,
    call_id: String,
) -> Result<(), RuntimeError> {
    let args = RuntimeBridgeCancelArgs {
        connection_id,
        call_id,
    };
    state
        .connection(&trusted_caller(&webview)?, &args.connection_id)?
        .cancel(&args.call_id);
    Ok(())
}

#[tauri::command]
fn runtime_detach<R: tauri::Runtime>(
    webview: Webview<R>,
    state: State<'_, RendererBridge>,
    connection_id: String,
) -> Result<(), RuntimeError> {
    let args = RuntimeBridgeConnectionArgs { connection_id };
    state.detach(&trusted_caller(&webview)?, &args.connection_id)
}

/// The app closes the same Runtime when it exits.
pub(crate) fn plugin<R: tauri::Runtime>(
    owner: Arc<NativeRuntime>,
) -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("client-runtime")
        .setup(move |app, _| {
            if !app.manage(RendererBridge::new(owner)) {
                return Err("Renderer Runtime bridge already installed".into());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            runtime_attach,
            runtime_request,
            runtime_give_file,
            runtime_take_file,
            runtime_observe,
            runtime_unobserve,
            runtime_cancel,
            runtime_detach
        ])
        .on_page_load(|webview, payload| {
            if matches!(payload.event(), tauri::webview::PageLoadEvent::Started) {
                if let Some(state) = webview.try_state::<RendererBridge>() {
                    state.retire_caller(webview.label());
                }
            }
        })
        .on_event(|app, event| {
            if let tauri::RunEvent::WindowEvent {
                label,
                event: tauri::WindowEvent::Destroyed,
                ..
            } = event
            {
                if let Some(state) = app.try_state::<RendererBridge>() {
                    state.retire_caller(label);
                }
            }
        })
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keychain::tests::TestStore;
    use bittery_client_core::{AuthClientConfig, ClientPlatform, RuntimeOutcome};

    #[tokio::test]
    async fn generated_plugin_commands_use_the_main_webview_capability() {
        use tauri::Listener;
        let directory = tempfile::tempdir().unwrap();
        let owner = Arc::new(
            native::open(
                directory.path(),
                TestStore::new(directory.path()).key().unwrap(),
                AuthClientConfig::new(
                    "bridge-command-test".into(),
                    ClientPlatform::Desktop,
                    "test".into(),
                )
                .unwrap(),
            )
            .await
            .unwrap(),
        );
        let app = tauri::test::mock_builder()
            .plugin(plugin(owner.clone()))
            // `test = true` skips the macOS Info.plist embed: the library's own
            // `generate_context!` already defines that symbol, so a second one fails to link.
            .build(tauri::generate_context!(test = true))
            .unwrap();
        let webview = tauri::WebviewWindowBuilder::new(
            &app,
            "main",
            tauri::WebviewUrl::App("index.html".into()),
        )
        .build()
        .unwrap();
        let invoke = |command: &str, body: serde_json::Value| {
            tauri::test::get_ipc_response(
                &webview,
                tauri::webview::InvokeRequest {
                    cmd: format!("plugin:client-runtime|{command}"),
                    callback: tauri::ipc::CallbackFn(0),
                    error: tauri::ipc::CallbackFn(1),
                    url: webview.url().unwrap(),
                    body: tauri::ipc::InvokeBody::Json(body),
                    headers: Default::default(),
                    invoke_key: tauri::test::INVOKE_KEY.into(),
                },
            )
        };
        let attachment = invoke("runtime_attach", serde_json::json!({}))
            .unwrap()
            .deserialize::<RuntimeBridgeAttachment>()
            .unwrap();
        let (events_tx, events_rx) = std::sync::mpsc::channel();
        let event_webview: &Webview<tauri::test::MockRuntime> = webview.as_ref();
        event_webview.listen(&attachment.event_name, move |event| {
            events_tx
                .send(serde_json::from_str::<RuntimeBridgeMessage>(event.payload()).unwrap())
                .unwrap();
        });
        let args = RuntimeBridgeCallArgs {
            connection_id: attachment.connection_id.clone(),
            call_id: "status".into(),
            payload_json: r#"{"type":"runtimeStatus","accountId":null}"#.into(),
        };
        invoke("runtime_observe", serde_json::to_value(args).unwrap()).unwrap();
        let projection = events_rx
            .recv_timeout(std::time::Duration::from_secs(1))
            .unwrap();
        assert!(projection.kind == RuntimeBridgeMessageKind::Projection);
        assert_eq!(projection.call_id, "status");
        let args = RuntimeBridgeCallArgs {
            connection_id: attachment.connection_id.clone(),
            call_id: "request".into(),
            payload_json: r#"{"type":"lock","accountId":"missing"}"#.into(),
        };
        invoke("runtime_request", serde_json::to_value(args).unwrap()).unwrap();
        let response = events_rx
            .recv_timeout(std::time::Duration::from_secs(1))
            .unwrap();
        assert!(response.kind == RuntimeBridgeMessageKind::Response);
        assert_eq!(response.call_id, "request");
        assert!(matches!(
            serde_json::from_str::<RuntimeOutcome>(&response.payload_json).unwrap(),
            RuntimeOutcome::Succeeded(_)
        ));
        for command in ["runtime_cancel", "runtime_unobserve"] {
            invoke(
                command,
                serde_json::to_value(RuntimeBridgeCancelArgs {
                    connection_id: attachment.connection_id.clone(),
                    call_id: "status".into(),
                })
                .unwrap(),
            )
            .unwrap();
        }
        invoke(
            "runtime_detach",
            serde_json::to_value(RuntimeBridgeConnectionArgs {
                connection_id: attachment.connection_id.clone(),
            })
            .unwrap(),
        )
        .unwrap();
        let error = invoke(
            "runtime_cancel",
            serde_json::to_value(RuntimeBridgeCancelArgs {
                connection_id: attachment.connection_id,
                call_id: "request".into(),
            })
            .unwrap(),
        )
        .err()
        .unwrap();
        assert_eq!(
            serde_json::from_value::<RuntimeError>(error).unwrap().code,
            RuntimeErrorCode::RuntimeClosed
        );
        let other = tauri::WebviewWindowBuilder::new(
            &app,
            "other",
            tauri::WebviewUrl::App("index.html".into()),
        )
        .build()
        .unwrap();
        let rejected = tauri::test::get_ipc_response(
            &other,
            tauri::webview::InvokeRequest {
                cmd: "plugin:client-runtime|runtime_attach".into(),
                callback: tauri::ipc::CallbackFn(0),
                error: tauri::ipc::CallbackFn(1),
                url: other.url().unwrap(),
                body: tauri::ipc::InvokeBody::Json(serde_json::json!({})),
                headers: Default::default(),
                invoke_key: tauri::test::INVOKE_KEY.into(),
            },
        );
        assert!(rejected.is_err());
        owner.shutdown().await.unwrap();
    }

    #[test]
    fn only_the_main_local_webview_may_attach() {
        for address in [
            "tauri://localhost/",
            "http://tauri.localhost/",
            "https://tauri.localhost/path",
        ] {
            let url = tauri::Url::parse(address).unwrap();
            assert!(is_trusted_caller("main", &url, None));
            assert!(!is_trusted_caller("other", &url, None));
        }
        for address in [
            "https://example.com",
            "http://localhost:3002",
            "tauri://remote/",
            "https://tauri.localhost:8443/",
            "http://user@tauri.localhost/",
        ] {
            assert!(!is_trusted_caller(
                "main",
                &tauri::Url::parse(address).unwrap(),
                None
            ));
        }
        let development_url = tauri::Url::parse("http://localhost:3002").unwrap();
        assert!(is_trusted_caller(
            "main",
            &development_url.join("/app").unwrap(),
            Some(&development_url)
        ));
        assert!(!is_trusted_caller(
            "main",
            &tauri::Url::parse("http://localhost:3003").unwrap(),
            Some(&development_url)
        ));
        assert!(!is_trusted_caller(
            "main",
            &tauri::Url::parse("http://user@localhost:3002").unwrap(),
            Some(&development_url)
        ));
    }

    #[tokio::test]
    async fn attachment_ids_are_caller_scoped_and_navigation_retires_only_the_caller() {
        let directory = tempfile::tempdir().unwrap();
        let owner = Arc::new(
            native::open(
                directory.path(),
                TestStore::new(directory.path()).key().unwrap(),
                AuthClientConfig::new("bridge-test".into(), ClientPlatform::Desktop, "test".into())
                    .unwrap(),
            )
            .await
            .unwrap(),
        );
        let bridge = RendererBridge::new(owner.clone());
        let first = bridge.attach("main");
        let other = bridge.attach("another");
        assert!(bridge.connection("main", &first.connection_id).is_ok());
        assert!(bridge.connection("another", &first.connection_id).is_err());
        assert!(bridge.detach("another", &first.connection_id).is_err());
        let old = bridge.connection("main", &first.connection_id).unwrap();
        let replacement = bridge.attach("main");
        assert!(bridge.connection("main", &first.connection_id).is_err());
        assert_eq!(
            old.request("request".into(), r#"{"type":"wipe"}"#, |_, _| {})
                .err()
                .unwrap()
                .code,
            RuntimeErrorCode::RuntimeClosed
        );
        bridge.retire_caller("main");
        assert!(bridge
            .connection("main", &replacement.connection_id)
            .is_err());
        assert!(bridge.connection("another", &other.connection_id).is_ok());
        bridge.detach("another", &other.connection_id).unwrap();
        owner.shutdown().await.unwrap();
    }
}
