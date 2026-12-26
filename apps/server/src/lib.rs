pub(crate) mod app;
pub(crate) mod config;
pub mod db;
pub(crate) mod domains;
pub(crate) mod http;
pub(crate) mod integrations;
mod jobs;
pub(crate) mod shared;
#[cfg(test)]
pub(crate) mod test_support;

pub(crate) mod shapes {
    pub(crate) use crate::domains::auth::shape::*;
    pub(crate) use crate::domains::shares::shape::*;
    pub(crate) use crate::domains::sync::shape::*;
    pub(crate) use crate::domains::vaults::shapes::*;
    pub(crate) use crate::shared::shapes::*;
}

pub use app::ServerRuntime;
pub(crate) use app::{create_app, AppState};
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
