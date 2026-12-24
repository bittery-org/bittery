//! The keys of other people. Nothing is shared with a key that the person has not compared.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use bittery_crypto_core::rsa::rsa_public_key_fingerprint;

async fn device() -> TestRuntime {
    TestRuntime::start(&TestServer::new()).await
}

async fn scope(device: &TestRuntime) -> String {
    let request = RuntimeRequest::RecipientKeyScope {
        account_id: account(),
    };
    match device.request(request).await.unwrap() {
        RuntimeResponse::RecipientKeyScope { scope } => scope,
        other => panic!("expected a scope, got {other:?}"),
    }
}

fn verify(scope: &str, public_key: &str, fingerprint: &str) -> RuntimeRequest {
    RuntimeRequest::VerifyRecipientKey {
        account_id: account(),
        recipient_user_id: "recipient".into(),
        public_key: public_key.into(),
        expected_fingerprint: fingerprint.into(),
        scope: scope.into(),
    }
}

/// Whether something may be shared with this key.
fn use_key(scope: &str, public_key: &str) -> RuntimeRequest {
    RuntimeRequest::VerifiedRecipientKey {
        account_id: account(),
        recipient_user_id: "recipient".into(),
        public_key: public_key.into(),
        scope: scope.into(),
    }
}

async fn refusal(device: &TestRuntime, request: RuntimeRequest) -> RuntimeErrorCode {
    device.request(request).await.unwrap_err().code
}

#[tokio::test]
async fn only_a_key_whose_fingerprint_was_compared_can_be_used() {
    let device = device().await;
    let (real, attacker) = crate::recipient_keys::tests::identities();
    let fingerprint = rsa_public_key_fingerprint(&real.public_key).unwrap();
    let scope = scope(&device).await;
    let unverified = refusal(&device, use_key(&scope, &real.public_key)).await;
    assert_eq!(unverified, RuntimeErrorCode::RecipientKeyUnverified);
    let another = verify(&scope, &attacker.public_key, &fingerprint);
    assert_eq!(
        refusal(&device, another).await,
        RuntimeErrorCode::RecipientFingerprintMismatch
    );

    // What could not be stored does not count.
    device.disk.is_full.store(true, Ordering::SeqCst);
    let compared = verify(&scope, &real.public_key, &fingerprint);
    assert!(device.request(compared.clone()).await.is_err());
    device.disk.is_full.store(false, Ordering::SeqCst);
    let unverified = refusal(&device, use_key(&scope, &real.public_key)).await;
    assert_eq!(unverified, RuntimeErrorCode::RecipientKeyUnverified);

    device.request(compared).await.unwrap();
    let answer = device.request(use_key(&scope, &real.public_key)).await;
    assert!(matches!(
        answer.unwrap(),
        RuntimeResponse::VerifiedRecipientKey { public_key } if public_key == real.public_key
    ));
    let changed = refusal(&device, use_key(&scope, &attacker.public_key)).await;
    assert_eq!(changed, RuntimeErrorCode::RecipientKeyChanged);
}

/// A page that was open before the Lock compared for a Session that is over.
#[tokio::test]
async fn a_comparison_counts_only_for_the_session_it_was_made_in() {
    let device = device().await;
    let (real, _) = crate::recipient_keys::tests::identities();
    let fingerprint = rsa_public_key_fingerprint(&real.public_key).unwrap();
    let before = scope(&device).await;
    let compared = verify(&before, &real.public_key, &fingerprint);
    device.request(compared).await.unwrap();
    device.lock().await;
    let locked = refusal(&device, use_key(&before, &real.public_key)).await;
    assert_eq!(locked, RuntimeErrorCode::AuthenticationRequired);

    device.unlock().await;

    let late = refusal(&device, use_key(&before, &real.public_key)).await;
    assert_eq!(late, RuntimeErrorCode::Cancelled);
    let now = scope(&device).await;
    device
        .request(use_key(&now, &real.public_key))
        .await
        .unwrap();
}

#[tokio::test]
async fn the_own_fingerprint_is_that_of_the_private_key() {
    let device = device().await;
    let own = RuntimeRequest::OwnKeyFingerprint {
        account_id: account(),
    };
    let RuntimeResponse::OwnKeyFingerprint { fingerprint, .. } = device.request(own).await.unwrap()
    else {
        panic!("expected the own fingerprint")
    };
    let public_key = &crate::test_fixtures::rsa_identity().public_key;
    assert_eq!(fingerprint, rsa_public_key_fingerprint(public_key).unwrap());
}
