//! The app for `apps/extension/tests/browser/desktop.spec.ts`: everything but its window. A real browser
//! starts the real native host, and the test says here what the person does in the app.

use super::*;
use async_trait::async_trait;
use bittery_client_core::{
    AccountId, BiometricKind, BiometricPort, BiometricPromptResult, RuntimeError,
};
use std::io::BufRead;

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Person {
    server_url: String,
    email: String,
    master_password: String,
    secret_key: String,
}

/// A finger that is always there.
struct Finger;

#[async_trait]
impl BiometricPort for Finger {
    async fn hardware(&self) -> Result<BiometricHardware, RuntimeError> {
        Ok(BiometricHardware {
            has_hardware: true,
            is_enrolled: true,
            kind: Some(BiometricKind::TouchId),
        })
    }

    async fn authenticate(&self, _: &str, _: RequestCancellation) -> BiometricPromptResult {
        println!("finger");
        BiometricPromptResult::Authenticated
    }
}

#[test]
#[ignore = "the browser test of the extension starts it"]
fn the_app_for_the_browser_test() {
    let person = std::env::var("BITTERY_BROWSER_TEST_PERSON").unwrap();
    let person: Person = serde_json::from_str(&person).unwrap();
    let app = tauri::test::mock_app();
    let handle = app.handle().clone();
    let (heard, mut orders) = tokio::sync::mpsc::unbounded_channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            heard.send(line.unwrap()).unwrap();
        }
    });
    tauri::async_runtime::block_on(async move {
        let key = crate::keychain::device_key("browser-test").await.unwrap();
        let runtime = crate::runtime_host::open(&handle, key).await.unwrap();
        let core = runtime.core();
        core.install_biometric_port(Arc::new(Finger));
        let ask = |request| core.request(request, RequestCancellation::new());
        let signed_in = ask(RuntimeRequest::SignIn {
            server_url: person.server_url,
            email: person.email,
            master_password: person.master_password.clone(),
            secret_key: person.secret_key,
            insecure_transport_confirmed: true,
        });
        let RuntimeResponse::SignedIn { account_id, .. } = signed_in.await.unwrap() else {
            panic!("nobody is signed in")
        };
        let account_id: AccountId = account_id;
        ask(RuntimeRequest::SetBiometricEnabled {
            account_id: account_id.clone(),
            enabled: true,
        })
        .await
        .unwrap();
        let browsers = Browsers::start(&handle, core.clone()).unwrap();
        browsers.tell(AppColors::Dark, "open your items".into());
        println!("ready");
        while let Some(order) = orders.recv().await {
            match order.as_str() {
                "lock" => core.lock_everything().await.unwrap(),
                "unlock" => {
                    let master_password = person.master_password.clone();
                    let account_id = account_id.clone();
                    let unlock = RuntimeRequest::QuickUnlock {
                        account_id,
                        master_password,
                    };
                    ask(unlock).await.unwrap();
                }
                "off" => browsers.turn(false).await.unwrap(),
                "on" => browsers.turn(true).await.unwrap(),
                "look" => {}
                other => panic!("nobody knows {other}"),
            }
            let is_open = core.accounts_for_extension().unwrap()[0].is_open;
            println!("{order}: {}", if is_open { "open" } else { "locked" });
        }
    });
}
