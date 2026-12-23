const WEB_DECLARATIONS: &str =
    include_str!("../../../../crypto/wasm/generated/wasm-bindgen/index.d.ts");
const WEB_BINDING_SOURCE: &str = include_str!("../src/web.rs");

#[test]
fn web_open_and_close_are_asynchronous() {
    assert!(WEB_DECLARATIONS.contains("open(): Promise<void>;"));
    assert!(WEB_DECLARATIONS.contains("close(): Promise<void>"));
}

#[test]
fn web_close_cancels_binding_requests_before_waiting_for_core_close() {
    let close = WEB_BINDING_SOURCE
        .find("pub async fn close(&self)")
        .expect("Web close method");
    let close_body = &WEB_BINDING_SOURCE[close..];
    let cancel = close_body
        .find("cancellation.cancel();")
        .expect("binding request cancellation");
    let core_close = close_body
        .find("self.inner.close().await;")
        .expect("Core close await");

    assert!(cancel < core_close);
}

/// The core loop is a plain future with no scheduler of its own, so an unspawned one means an
/// Operation accepted offline is durable and never sent.
#[test]
fn the_web_runtime_drives_the_operation_dispatch_loop() {
    assert!(
        WEB_BINDING_SOURCE.contains("spawn_local(Arc::clone(&inner).run_operation_dispatch());")
    );
}
