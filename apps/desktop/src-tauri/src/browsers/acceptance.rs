//! The app for `apps/extension/tests/browser/desktop.spec.ts`: everything but its window. A real browser
//! starts the real native host, and the test says here what the person does in the app.

use super::*;
use crate::keychain::tests::TestStore;
use async_trait::async_trait;
use bittery_client_core::{
    AccountId, BiometricKind, BiometricPort, BiometricPromptResult, ObservationRequest,
    ObservationSink, RuntimeError, RuntimeProjection,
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

/// What a page would show first.
#[derive(Default)]
struct Shown(std::sync::Mutex<Option<RuntimeProjection>>);

impl ObservationSink for Shown {
    fn publish(&self, projection: RuntimeProjection) {
        *self.0.lock().unwrap() = Some(projection);
    }

    fn retract(&self) {}
}

fn look_at(core: &Arc<Runtime>, request: ObservationRequest) -> Option<RuntimeProjection> {
    let shown = Arc::new(Shown::default());
    drop(core.observe(request, shown.clone()).unwrap());
    let shown = shown.0.lock().unwrap().take();
    shown
}

fn stored_account(core: &Arc<Runtime>) -> Option<AccountId> {
    let request = ObservationRequest::RuntimeStatus { account_id: None };
    let Some(RuntimeProjection::RuntimeStatus(status)) = look_at(core, request) else {
        panic!("Core says nothing about its Accounts")
    };
    Some(status.accounts.first()?.account_id.clone())
}

fn titles(core: &Arc<Runtime>, account_id: &AccountId) -> String {
    let account_id = account_id.clone();
    let shown = look_at(core, ObservationRequest::Items { account_id });
    let Some(RuntimeProjection::Items(shown)) = shown else {
        return String::new();
    };
    let titles = shown.items.iter().map(|item| item.data.title());
    titles.collect::<Vec<_>>().join(", ")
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
        // As the store of a system it outlives the app, or the second start could open nothing of the first one.
        let folder = handle.path().app_data_dir().unwrap();
        std::fs::create_dir_all(&folder).unwrap();
        let key = TestStore::new(&folder).key().unwrap();
        let client = bittery_client_native::NativeHttpClient::new().unwrap();
        let runtime = crate::runtime_host::open(&handle, key, client)
            .await
            .unwrap();
        let core = runtime.core();
        core.install_biometric_port(Arc::new(Finger));
        let ask = |request| core.request(request, RequestCancellation::new());
        // From the second start on everything comes from the files of the first one.
        let account_id = if let Some(account_id) = stored_account(core) {
            let unlock = RuntimeRequest::QuickUnlock {
                account_id: account_id.clone(),
                master_password: person.master_password.clone(),
            };
            ask(unlock).await.unwrap();
            println!("stored: {}", titles(core, &account_id));
            account_id
        } else {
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
            ask(RuntimeRequest::SetBiometricEnabled {
                account_id: account_id.clone(),
                enabled: true,
            })
            .await
            .unwrap();
            account_id
        };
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
                "read" => println!("read: {}", titles(core, &account_id)),
                "settings" => {
                    browsers.link();
                }
                "no" | "yes" => {
                    let question = loop {
                        if let Some(question) = browsers.question() {
                            break question;
                        }
                        tokio::time::sleep(Duration::from_millis(20)).await;
                    };
                    assert_eq!(question.browser.as_deref(), Some("Google Chrome"));
                    tokio::time::sleep(question::READABLE_AFTER).await;
                    let password = (order == "yes").then(|| person.master_password.clone());
                    let answer = AnswerBrowserArgs {
                        id: question.id,
                        account_ids: vec![account_id.as_str().into()],
                        master_password: password,
                        prompt_message: None,
                    };
                    browsers.answer(answer).await.unwrap();
                }
                other => panic!("nobody knows {other}"),
            }
            let is_open = core.accounts_for_extension().unwrap()[0].is_open;
            println!("{order}: {}", if is_open { "open" } else { "locked" });
        }
    });
}
