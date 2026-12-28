pub(crate) mod app;
pub(crate) mod config;
mod data_folder;
pub mod db;
pub(crate) mod domains;
pub(crate) mod http;
pub(crate) mod integrations;
mod jobs;
pub(crate) mod shared;
#[cfg(test)]
pub(crate) mod test_support;

pub use app::private_access::PrivateAccess;
pub use app::share_listener::DesktopShareLinks;
pub(crate) use app::{create_app, AppState};
pub use app::{Ended, ServerRuntime};
pub use data_folder::backup::{
    desktop_restore, finish_move, is_retired, move_pending, new_backup_key, BackupControl,
};
pub use data_folder::commands::run as run_command;
pub(crate) use domains::auth::request_context_middleware;
pub(crate) use http::middleware::{
    catch_panic_layer, edge_http_middleware, http_trace_layer, EdgeHttpConfig,
};
pub(crate) use http::openapi::create_api_router;
pub use http::openapi::openapi_json;
pub(crate) use http::openapi::response_headers as api_response_headers;
pub(crate) use http::public::create_public_http_router;
pub(crate) use jobs::JobRunner;
pub(crate) use shared::error;
