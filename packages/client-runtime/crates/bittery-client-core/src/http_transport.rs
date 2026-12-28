use crate::{
    device_timer::{upload_ms, within, DeviceTimer, SystemDeviceTimer},
    RequestCancellation, RuntimeError, RuntimeErrorCode,
};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, sync::Arc};
use zeroize::{Zeroize, Zeroizing};

mod stream;
pub(crate) use stream::{HttpByteStream, HttpStreamOpening};
pub use stream::{HttpStreamCommand, HttpStreamResponse};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "UPPERCASE")]
pub enum HttpMethod {
    Get,
    Head,
    Post,
    Put,
    Patch,
    Delete,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HttpHeader {
    pub name: String,
    pub value: String,
}

/// The Session and what opens the Server travel in headers.
impl std::fmt::Debug for HttpHeader {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: [redacted]", self.name)
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HttpRequest {
    #[cfg_attr(feature = "generators", schemars(length(min = 1)))]
    pub dispatch_id: String,
    pub method: HttpMethod,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tls_pin: Option<crate::TlsPin>,
    pub headers: Vec<HttpHeader>,
    pub body: Vec<u8>,
    pub max_response_bytes: u32,
    /// It still has to arrive when the page closes or loads again. Then nobody hears the answer.
    pub outlives_page: bool,
}

/// Neither what it sends nor what is signed into its address.
impl std::fmt::Debug for HttpRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("HttpRequest")
            .field("dispatch_id", &self.dispatch_id)
            .field("method", &self.method)
            .field("url", &self.url.split(['?', '#']).next())
            .field("headers", &self.headers)
            .field("body_bytes", &self.body.len())
            .finish_non_exhaustive()
    }
}

impl Drop for HttpRequest {
    fn drop(&mut self) {
        self.body.zeroize();
    }
}

/// Caller-facing request intent; adapter correlation remains owned by the transport module.
pub(crate) struct HttpDispatch {
    method: HttpMethod,
    url: String,
    tls_pin: Option<crate::TlsPin>,
    routes: Option<crate::DirectRoutes>,
    headers: Vec<HttpHeader>,
    body: Zeroizing<Vec<u8>>,
    max_response_bytes: u32,
    outlives_page: bool,
}

impl HttpDispatch {
    pub(crate) fn with_tls_pin(
        mut self,
        pin: Option<crate::TlsPin>,
        routes: &crate::DirectRoutes,
    ) -> Self {
        self.routes = pin.map(|_| routes.clone());
        self.tls_pin = pin;
        self
    }

    pub(crate) fn outliving_the_page(mut self) -> Self {
        self.outlives_page = true;
        self
    }

    pub(crate) fn with_header(mut self, name: &str, value: &str) -> Self {
        self.headers.push(HttpHeader {
            name: name.to_owned(),
            value: value.to_owned(),
        });
        self
    }

    pub(crate) fn new(
        method: HttpMethod,
        url: String,
        headers: Vec<HttpHeader>,
        body: Vec<u8>,
        max_response_bytes: u32,
    ) -> Self {
        Self {
            method,
            url,
            tls_pin: None,
            routes: None,
            headers,
            body: Zeroizing::new(body),
            max_response_bytes,
            outlives_page: false,
        }
    }

    fn into_request(mut self, dispatch_id: String) -> HttpRequest {
        HttpRequest {
            dispatch_id,
            method: self.method,
            url: self.url,
            tls_pin: self.tls_pin,
            headers: self.headers,
            body: std::mem::take(&mut *self.body),
            max_response_bytes: self.max_response_bytes,
            outlives_page: self.outlives_page,
        }
    }
}

impl HttpRequest {
    pub fn validate(&self) -> Result<(), RuntimeError> {
        if self.dispatch_id.is_empty() {
            return Err(RuntimeError::invariant("HTTP dispatch identity is empty"));
        }
        if !is_absolute_url(&self.url) {
            return Err(RuntimeError::invariant("HTTP request URL is not absolute"));
        }
        if matches!(self.method, HttpMethod::Get | HttpMethod::Head) && !self.body.is_empty() {
            return Err(RuntimeError::invariant(
                "HTTP GET and HEAD requests cannot carry a body",
            ));
        }
        let mut names = HashSet::with_capacity(self.headers.len());
        for header in &self.headers {
            if !is_http_token(&header.name) {
                return Err(RuntimeError::invariant(
                    "HTTP request header name is invalid",
                ));
            }
            if header
                .value
                .as_bytes()
                .first()
                .is_some_and(|byte| matches!(byte, b' ' | b'\t'))
                || header
                    .value
                    .as_bytes()
                    .last()
                    .is_some_and(|byte| matches!(byte, b' ' | b'\t'))
            {
                return Err(RuntimeError::invariant(
                    "HTTP request header value requires host normalization",
                ));
            }
            if !names.insert(header.name.to_ascii_lowercase()) {
                return Err(RuntimeError::invariant(
                    "HTTP request header name is duplicated",
                ));
            }
        }
        Ok(())
    }
}

fn is_http_token(value: &str) -> bool {
    !value.is_empty()
        && value.bytes().all(|byte| {
            matches!(
                byte,
                b'a'..=b'z'
                    | b'A'..=b'Z'
                    | b'0'..=b'9'
                    | b'!'
                    | b'#'
                    | b'$'
                    | b'%'
                    | b'&'
                    | b'\''
                    | b'*'
                    | b'+'
                    | b'-'
                    | b'.'
                    | b'^'
                    | b'_'
                    | b'`'
                    | b'|'
                    | b'~'
            )
        })
}

fn is_absolute_url(value: &str) -> bool {
    let Some((scheme, remainder)) = value.split_once("://") else {
        return false;
    };
    !scheme.is_empty()
        && scheme.bytes().enumerate().all(|(index, byte)| match byte {
            b'a'..=b'z' | b'A'..=b'Z' => true,
            b'0'..=b'9' | b'+' | b'-' | b'.' => index > 0,
            _ => false,
        })
        && !remainder.is_empty()
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum HttpResponse {
    Completed {
        #[cfg_attr(feature = "generators", schemars(range(max = 599)))]
        status: u16,
        headers: Vec<HttpHeader>,
        body: Vec<u8>,
    },
    NetworkFailure,
    ResponseTooLarge,
    Cancelled,
}

/// The answer to a sign-in has the Session in its body.
impl std::fmt::Debug for HttpResponse {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Completed {
                status,
                headers,
                body,
            } => formatter
                .debug_struct("Completed")
                .field("status", status)
                .field("headers", headers)
                .field("body_bytes", &body.len())
                .finish(),
            Self::NetworkFailure => formatter.write_str("NetworkFailure"),
            Self::ResponseTooLarge => formatter.write_str("ResponseTooLarge"),
            Self::Cancelled => formatter.write_str("Cancelled"),
        }
    }
}

impl HttpResponse {
    fn validate(&self, max_response_bytes: u32) -> Result<(), RuntimeError> {
        if let Self::Completed { status, body, .. } = self {
            if *status != 0 && !(100..=599).contains(status) {
                return Err(RuntimeError::invariant(
                    "HTTP executor returned an invalid response status",
                ));
            }
            if u64::try_from(body.len()).unwrap_or(u64::MAX) > u64::from(max_response_bytes) {
                return Err(RuntimeError::invariant(
                    "HTTP executor returned a body beyond the requested maximum",
                ));
            }
        }
        Ok(())
    }
}

#[cfg(feature = "generators")]
#[derive(schemars::JsonSchema)]
pub(crate) struct HttpTransportContract {
    request: HttpRequest,
    response: HttpResponse,
    stream_command: stream::HttpStreamCommand,
    stream_response: stream::HttpStreamResponse,
}

#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
pub trait SerializedHttpExecutor: crate::ports::HostPort {
    async fn invoke(&self, request_json: Zeroizing<String>) -> Result<String, RuntimeError>;
    fn cancel(&self, dispatch_id: &str);

    /// Only the native executor needs the in-process route decision.
    async fn invoke_on(
        &self,
        request: Zeroizing<String>,
        _routes: Option<&crate::DirectRoutes>,
    ) -> Result<String, RuntimeError> {
        self.invoke(request).await
    }

    /// Only native TLS can check the pinned leaf at this exact origin.
    async fn verify_route(
        &self,
        _origin: &str,
        _pin: crate::TlsPin,
    ) -> Result<Vec<u8>, RuntimeError> {
        Err(RuntimeError::new(
            RuntimeErrorCode::AccessDenied,
            "native TLS required",
        ))
    }
}

fn invocation_failure(error: RuntimeError) -> RuntimeError {
    if error.code == RuntimeErrorCode::ServerKeyMismatch {
        return RuntimeError::new(error.code, "the Server key does not match");
    }
    RuntimeError::invariant("HTTP executor invocation failed")
}

/// Owns response validation, cancellation and the deadline behind the primitive host seam.
pub(crate) struct HttpTransport {
    executor: Arc<dyn SerializedHttpExecutor>,
    timer: Arc<dyn DeviceTimer>,
}

/// A polled host invocation owns cancellation until it completes or transfers its stream lease.
struct HttpDispatchLease {
    executor: Arc<dyn SerializedHttpExecutor>,
    dispatch_id: String,
    cancel_on_drop: bool,
}

impl HttpDispatchLease {
    fn new(executor: Arc<dyn SerializedHttpExecutor>, dispatch_id: String) -> Self {
        Self {
            executor,
            dispatch_id,
            cancel_on_drop: true,
        }
    }
}

impl Drop for HttpDispatchLease {
    fn drop(&mut self) {
        if self.cancel_on_drop {
            self.executor.cancel(&self.dispatch_id);
        }
    }
}

#[cfg(any(test, feature = "binding-test-harness"))]
struct UnavailableHttpExecutor;

#[cfg(any(test, feature = "binding-test-harness"))]
#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
impl SerializedHttpExecutor for UnavailableHttpExecutor {
    async fn invoke(
        &self,
        _request_json: zeroize::Zeroizing<String>,
    ) -> Result<String, RuntimeError> {
        Err(RuntimeError::invariant(
            "this Runtime has no production HTTP executor",
        ))
    }

    fn cancel(&self, _dispatch_id: &str) {}
}

impl HttpTransport {
    #[cfg_attr(
        target_arch = "wasm32",
        allow(
            clippy::arc_with_non_send_sync,
            reason = "the Runtime and its timer share one single-threaded Worker"
        )
    )]
    pub(crate) fn new(executor: Arc<dyn SerializedHttpExecutor>) -> Self {
        Self::with_timer(executor, Arc::new(SystemDeviceTimer))
    }

    pub(crate) fn with_timer(
        executor: Arc<dyn SerializedHttpExecutor>,
        timer: Arc<dyn DeviceTimer>,
    ) -> Self {
        Self { executor, timer }
    }

    pub(crate) async fn verify_route(
        &self,
        origin: &str,
        pin: crate::TlsPin,
    ) -> Result<crate::server_contract::ApiMetadata, RuntimeError> {
        let bytes = self.executor.verify_route(origin, pin).await?;
        serde_json::from_slice(&bytes).map_err(|_| {
            RuntimeError::new(
                RuntimeErrorCode::ConnectionRequired,
                "invalid Server metadata",
            )
        })
    }

    /// Measures the deadline of everything that goes over the network.
    pub(crate) fn timer(&self) -> &dyn DeviceTimer {
        &*self.timer
    }

    #[cfg(any(test, feature = "binding-test-harness"))]
    pub(crate) fn unavailable() -> Self {
        Self::new(Arc::new(UnavailableHttpExecutor))
    }

    /// A Server that does not answer in time is a network failure like any other.
    pub(crate) async fn execute(
        &self,
        dispatch: HttpDispatch,
        cancellation: RequestCancellation,
    ) -> Result<HttpResponse, RuntimeError> {
        self.execute_with_dispatch_id(dispatch, cancellation, bittery_crypto_core::generate_uuid())
            .await
    }

    async fn execute_with_dispatch_id(
        &self,
        dispatch: HttpDispatch,
        cancellation: RequestCancellation,
        dispatch_id: String,
    ) -> Result<HttpResponse, RuntimeError> {
        let routes = dispatch.routes.clone();
        let request = dispatch.into_request(dispatch_id);
        request.validate()?;
        if cancellation.is_cancelled() {
            return Ok(HttpResponse::Cancelled);
        }

        let request_json = Zeroizing::new(
            crate::wire::secret_json(&request)
                .map_err(|_| RuntimeError::invariant("HTTP request could not be serialized"))?,
        );
        let dispatch_id = request.dispatch_id.clone();
        let max_response_bytes = request.max_response_bytes;
        let deadline_ms = upload_ms(request.body.len() as u64);
        drop(request);
        let executor = self.executor.clone();
        let invocation = async move {
            let mut lease = HttpDispatchLease::new(executor, dispatch_id);
            let result = lease
                .executor
                .invoke_on(request_json, routes.as_ref())
                .await;
            lease.cancel_on_drop = false;
            result
        };

        tokio::select! {
            biased;
            () = cancellation.cancelled() => {
                Ok(HttpResponse::Cancelled)
            }
            result = within(&*self.timer, deadline_ms, invocation) => {
                let Some(result) = result else {
                    return Ok(HttpResponse::NetworkFailure);
                };
                let response_json = result.map_err(invocation_failure)?;
                let response: HttpResponse = serde_json::from_str(&response_json)
                    .map_err(|_| RuntimeError::invariant("HTTP executor response is invalid"))?;
                response.validate(max_response_bytes)?;
                Ok(response)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Mutex,
    };
    use tokio::sync::{oneshot, Notify};

    struct StubExecutor {
        response: Mutex<Option<Result<String, RuntimeError>>>,
        requests: Mutex<Vec<String>>,
        cancellations: Mutex<Vec<String>>,
    }

    impl StubExecutor {
        fn responding(response: impl Into<String>) -> Self {
            Self {
                response: Mutex::new(Some(Ok(response.into()))),
                requests: Mutex::new(Vec::new()),
                cancellations: Mutex::new(Vec::new()),
            }
        }
    }

    #[async_trait]
    impl SerializedHttpExecutor for StubExecutor {
        async fn invoke(
            &self,
            request_json: zeroize::Zeroizing<String>,
        ) -> Result<String, RuntimeError> {
            self.requests.lock().unwrap().push(request_json.to_string());
            self.response.lock().unwrap().take().unwrap()
        }

        fn cancel(&self, dispatch_id: &str) {
            self.cancellations
                .lock()
                .unwrap()
                .push(dispatch_id.to_owned());
        }
    }

    /// Time that is over as soon as somebody waits for it.
    struct NoTimeLeft(Mutex<Vec<u64>>);

    #[async_trait]
    impl DeviceTimer for NoTimeLeft {
        async fn sleep_ms(&self, milliseconds: u64) {
            self.0.lock().unwrap().push(milliseconds);
        }
    }

    #[tokio::test]
    async fn a_server_that_never_answers_is_a_network_failure() {
        struct Silent(Mutex<Vec<String>>);
        #[async_trait]
        impl SerializedHttpExecutor for Silent {
            async fn invoke(&self, _: zeroize::Zeroizing<String>) -> Result<String, RuntimeError> {
                std::future::pending().await
            }
            fn cancel(&self, dispatch_id: &str) {
                self.0.lock().unwrap().push(dispatch_id.to_owned());
            }
        }
        let executor = Arc::new(Silent(Mutex::default()));
        let timer = Arc::new(NoTimeLeft(Mutex::default()));
        let transport = HttpTransport::with_timer(executor.clone(), timer.clone());
        let large = HttpDispatch {
            body: Zeroizing::new(vec![0; 1024 * 1024]),
            ..request(2)
        };
        for dispatch in [request(2), large] {
            let answer = transport
                .execute(dispatch, RequestCancellation::new())
                .await
                .unwrap();
            assert_eq!(answer, HttpResponse::NetworkFailure);
        }
        assert_eq!(*timer.0.lock().unwrap(), [30_000, 62_000]);
        assert_eq!(executor.0.lock().unwrap().len(), 2, "the host lets both go");
        let opened = transport
            .open_stream(request(2), RequestCancellation::new())
            .await
            .unwrap();
        assert!(matches!(opened, HttpStreamOpening::Unavailable));
    }

    fn request(max_response_bytes: u32) -> HttpDispatch {
        HttpDispatch::new(
            HttpMethod::Post,
            "https://vault.example.test/auth/start".to_owned(),
            vec![
                HttpHeader {
                    name: "x-first".to_owned(),
                    value: "one".to_owned(),
                },
                HttpHeader {
                    name: "x-second".to_owned(),
                    value: "two".to_owned(),
                },
            ],
            vec![0, 1, 255],
            max_response_bytes,
        )
    }

    #[tokio::test]
    async fn serializes_exact_request_bytes_and_preserves_header_order() {
        let executor = Arc::new(StubExecutor::responding(
            r#"{"type":"completed","status":201,"headers":[{"name":"set-cookie","value":"a"},{"name":"set-cookie","value":"b"}],"body":[9,8]}"#,
        ));
        let result = HttpTransport::new(executor.clone())
            .execute_with_dispatch_id(
                request(2),
                RequestCancellation::new(),
                "dispatch-7".to_owned(),
            )
            .await
            .unwrap();

        assert_eq!(
            executor.requests.lock().unwrap().as_slice(),
            [
                r#"{"dispatchId":"dispatch-7","method":"POST","url":"https://vault.example.test/auth/start","headers":[{"name":"x-first","value":"one"},{"name":"x-second","value":"two"}],"body":[0,1,255],"maxResponseBytes":2,"outlivesPage":false}"#
            ]
        );
        assert_eq!(
            result,
            HttpResponse::Completed {
                status: 201,
                headers: vec![
                    HttpHeader {
                        name: "set-cookie".to_owned(),
                        value: "a".to_owned()
                    },
                    HttpHeader {
                        name: "set-cookie".to_owned(),
                        value: "b".to_owned()
                    },
                ],
                body: vec![9, 8],
            }
        );
        assert!(executor.cancellations.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn rejects_get_and_head_bodies_before_host_invocation() {
        for method in [HttpMethod::Get, HttpMethod::Head] {
            let executor = Arc::new(StubExecutor::responding(r#"{"type":"networkFailure"}"#));
            let dispatch = HttpDispatch::new(
                method,
                "https://vault.example.test/auth/start".into(),
                vec![],
                vec![1],
                0,
            );
            let error = HttpTransport::new(executor.clone())
                .execute_with_dispatch_id(dispatch, RequestCancellation::new(), "dispatch-7".into())
                .await
                .unwrap_err();
            assert_eq!(error.code, RuntimeErrorCode::InvariantViolation);
            assert!(executor.requests.lock().unwrap().is_empty());
        }
    }

    #[tokio::test]
    async fn rejects_ambiguous_or_normalized_request_headers_before_host_invocation() {
        let cases = [
            vec![
                HttpHeader {
                    name: "content-type".into(),
                    value: "application/json".into(),
                },
                HttpHeader {
                    name: "Content-Type".into(),
                    value: "text/plain".into(),
                },
            ],
            vec![HttpHeader {
                name: "not a token".into(),
                value: "value".into(),
            }],
            vec![HttpHeader {
                name: "x-test".into(),
                value: " leading".into(),
            }],
            vec![HttpHeader {
                name: "x-test".into(),
                value: "trailing\t".into(),
            }],
        ];

        for headers in cases {
            let executor = Arc::new(StubExecutor::responding(r#"{"type":"networkFailure"}"#));
            let dispatch = HttpDispatch::new(
                HttpMethod::Post,
                "https://vault.example.test/auth/start".into(),
                headers,
                vec![],
                0,
            );
            let error = HttpTransport::new(executor.clone())
                .execute_with_dispatch_id(dispatch, RequestCancellation::new(), "dispatch-7".into())
                .await
                .unwrap_err();
            assert_eq!(error.code, RuntimeErrorCode::InvariantViolation);
            assert!(executor.requests.lock().unwrap().is_empty());
        }
    }

    #[tokio::test]
    async fn returns_opaque_status_zero_to_rust_policy() {
        let executor = Arc::new(StubExecutor::responding(
            r#"{"type":"completed","status":0,"headers":[],"body":[]}"#,
        ));
        let result = HttpTransport::new(executor)
            .execute_with_dispatch_id(
                request(0),
                RequestCancellation::new(),
                "dispatch-7".to_owned(),
            )
            .await
            .unwrap();
        assert_eq!(
            result,
            HttpResponse::Completed {
                status: 0,
                headers: vec![],
                body: vec![],
            }
        );
    }

    #[tokio::test]
    async fn generated_dispatch_identity_is_nonempty_and_request_validation_precedes_host_call() {
        let executor = Arc::new(StubExecutor::responding(r#"{"type":"networkFailure"}"#));
        let result = HttpTransport::new(executor.clone())
            .execute(request(0), RequestCancellation::new())
            .await
            .unwrap();
        assert_eq!(result, HttpResponse::NetworkFailure);
        let request: serde_json::Value =
            serde_json::from_str(&executor.requests.lock().unwrap()[0]).unwrap();
        assert!(!request["dispatchId"].as_str().unwrap().is_empty());

        let invalid = HttpDispatch::new(HttpMethod::Get, "relative/path".into(), vec![], vec![], 0);
        let error = HttpTransport::new(executor.clone())
            .execute_with_dispatch_id(invalid, RequestCancellation::new(), "dispatch-8".to_owned())
            .await
            .unwrap_err();
        assert_eq!(error.code, RuntimeErrorCode::InvariantViolation);
        assert_eq!(executor.requests.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn cancellation_wakeup_is_not_missed_before_or_after_waiter_subscription() {
        let before = RequestCancellation::new();
        before.cancel();
        tokio::time::timeout(std::time::Duration::from_millis(50), before.cancelled())
            .await
            .unwrap();

        let after = RequestCancellation::new();
        let waiter = after.cancelled();
        tokio::pin!(waiter);
        assert!(
            tokio::time::timeout(std::time::Duration::from_millis(1), &mut waiter)
                .await
                .is_err()
        );
        after.cancel();
        tokio::time::timeout(std::time::Duration::from_millis(50), waiter)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn rejects_malformed_unknown_and_oversized_responses() {
        for response in [
            r#"{"type":"completed","status":99,"headers":[],"body":[]}"#,
            r#"{"type":"completed","status":200,"headers":[],"body":[1,2],"extra":true}"#,
            r#"{"type":"newFutureVariant"}"#,
            r#"{"type":"completed","status":200,"headers":[],"body":[1,2,3]}"#,
        ] {
            let error = HttpTransport::new(Arc::new(StubExecutor::responding(response)))
                .execute_with_dispatch_id(
                    request(2),
                    RequestCancellation::new(),
                    "dispatch-7".to_owned(),
                )
                .await
                .unwrap_err();
            assert_eq!(error.code, RuntimeErrorCode::InvariantViolation);
        }
    }

    #[tokio::test]
    async fn redacts_executor_contract_errors_as_invariant_failures() {
        let executor = Arc::new(StubExecutor {
            response: Mutex::new(Some(Err(RuntimeError::new(
                RuntimeErrorCode::RuntimeClosed,
                "host detail must not cross the seam",
            )))),
            requests: Mutex::new(Vec::new()),
            cancellations: Mutex::new(Vec::new()),
        });
        let error = HttpTransport::new(executor)
            .execute_with_dispatch_id(
                request(4),
                RequestCancellation::new(),
                "dispatch-7".to_owned(),
            )
            .await
            .unwrap_err();
        assert_eq!(error.code, RuntimeErrorCode::InvariantViolation);
        assert_eq!(error.message, "HTTP executor invocation failed");
    }

    struct BlockingExecutor {
        invoked: Notify,
        release: Mutex<Option<oneshot::Receiver<String>>>,
        invoke_count: AtomicUsize,
        cancel_count: AtomicUsize,
    }

    #[async_trait]
    impl SerializedHttpExecutor for BlockingExecutor {
        async fn invoke(
            &self,
            _request_json: zeroize::Zeroizing<String>,
        ) -> Result<String, RuntimeError> {
            self.invoke_count.fetch_add(1, Ordering::SeqCst);
            self.invoked.notify_one();
            let release = self.release.lock().unwrap().take().unwrap();
            release.await.map_err(|_| {
                RuntimeError::new(RuntimeErrorCode::RuntimeClosed, "test response dropped")
            })
        }

        fn cancel(&self, dispatch_id: &str) {
            assert_eq!(dispatch_id, "dispatch-7");
            self.cancel_count.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[tokio::test]
    async fn cancellation_before_invoke_makes_no_host_call() {
        let (release, receiver) = oneshot::channel();
        let executor = Arc::new(BlockingExecutor {
            invoked: Notify::new(),
            release: Mutex::new(Some(receiver)),
            invoke_count: AtomicUsize::new(0),
            cancel_count: AtomicUsize::new(0),
        });
        let cancellation = RequestCancellation::new();
        cancellation.cancel();
        let result = HttpTransport::new(executor.clone())
            .execute_with_dispatch_id(request(1), cancellation, "dispatch-7".to_owned())
            .await
            .unwrap();
        drop(release);
        assert_eq!(result, HttpResponse::Cancelled);
        assert_eq!(executor.invoke_count.load(Ordering::SeqCst), 0);
        assert_eq!(executor.cancel_count.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn cancellation_during_invoke_cancels_once_and_ignores_late_completion() {
        let (release, receiver) = oneshot::channel();
        let executor = Arc::new(BlockingExecutor {
            invoked: Notify::new(),
            release: Mutex::new(Some(receiver)),
            invoke_count: AtomicUsize::new(0),
            cancel_count: AtomicUsize::new(0),
        });
        let cancellation = RequestCancellation::new();
        let transport = HttpTransport::new(executor.clone());
        let execution = transport.execute_with_dispatch_id(
            request(1),
            cancellation.clone(),
            "dispatch-7".to_owned(),
        );
        tokio::pin!(execution);

        tokio::select! {
            _ = executor.invoked.notified() => {}
            result = &mut execution => panic!("invoke completed early: {result:?}"),
        }
        cancellation.cancel();
        cancellation.cancel();
        assert_eq!(execution.await.unwrap(), HttpResponse::Cancelled);
        assert_eq!(executor.cancel_count.load(Ordering::SeqCst), 1);
        assert!(release
            .send(r#"{"type":"completed","status":200,"headers":[],"body":[]}"#.to_owned())
            .is_err());
    }

    #[tokio::test]
    async fn dropping_a_polled_finite_dispatch_cancels_its_exact_host_invocation() {
        let (release, receiver) = oneshot::channel();
        let executor = Arc::new(BlockingExecutor {
            invoked: Notify::new(),
            release: Mutex::new(Some(receiver)),
            invoke_count: AtomicUsize::new(0),
            cancel_count: AtomicUsize::new(0),
        });
        let transport = HttpTransport::new(executor.clone());
        let mut execution = Box::pin(transport.execute_with_dispatch_id(
            request(1),
            RequestCancellation::new(),
            "dispatch-7".to_owned(),
        ));
        tokio::select! {
            _ = executor.invoked.notified() => {},
            _ = &mut execution => panic!("held dispatch completed"),
        }
        drop(execution);
        assert_eq!(executor.invoke_count.load(Ordering::SeqCst), 1);
        assert_eq!(executor.cancel_count.load(Ordering::SeqCst), 1);
        assert!(release
            .send(r#"{"type":"completed","status":200,"headers":[],"body":[]}"#.to_owned())
            .is_err());
    }

    #[test]
    fn debug_output_says_nothing_of_a_session() {
        let header = || HttpHeader {
            name: "Authorization".into(),
            value: "Bearer secret-token".into(),
        };
        let request = HttpRequest {
            dispatch_id: "one".into(),
            method: HttpMethod::Get,
            url: "https://vault.test/files/a?signature=secret-token".into(),
            tls_pin: None,
            headers: vec![header()],
            body: b"secret-token".to_vec(),
            max_response_bytes: 1,
            outlives_page: false,
        };
        let response = HttpResponse::Completed {
            status: 200,
            headers: vec![header()],
            body: b"secret-token".to_vec(),
        };
        let bytes = format!("{:?}", b"secret-token");
        for shown in [format!("{request:?}"), format!("{response:?}")] {
            assert!(!shown.contains("secret-token") && !shown.contains(&bytes[1..9]));
            assert!(shown.contains("Authorization"), "{shown}");
        }
    }
}
