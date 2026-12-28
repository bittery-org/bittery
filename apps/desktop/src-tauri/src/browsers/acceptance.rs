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
use zeroize::Zeroizing;

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Person {
    server_url: String,
    email: String,
    master_password: String,
    website: String,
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

    async fn seal(&self, _: &AccountId, secret: &[u8]) -> Result<Vec<u8>, RuntimeError> {
        Ok(secret.to_vec())
    }

    async fn open(
        &self,
        _: &AccountId,
        sealed: &[u8],
        _: &str,
        _: RequestCancellation,
    ) -> Result<Zeroizing<Vec<u8>>, BiometricPromptResult> {
        println!("finger");
        Ok(Zeroizing::new(sealed.to_vec()))
    }

    async fn forget(&self, _: &AccountId) {}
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
        let folder = handle.path().app_local_data_dir().unwrap();
        assert!(folder.starts_with(std::env::var("HOME").unwrap()));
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
            ask(RuntimeRequest::PrepareSignup).await.unwrap();
            let signed_in = ask(RuntimeRequest::CompleteSignup {
                server_url: person.server_url,
                email: person.email,
                name: "Frieda Holm".into(),
                vault_name: "Personal".into(),
                master_password: person.master_password.clone().into(),
                invitation_token: None,
                insecure_transport_confirmed: true,
            });
            let RuntimeResponse::SignupCompleted {
                account_id: Some(account_id),
            } = signed_in.await.unwrap()
            else {
                panic!("nobody is signed in")
            };
            let vault_id = loop {
                let request = ObservationRequest::Items {
                    account_id: account_id.clone(),
                };
                if let Some(RuntimeProjection::Items(items)) = look_at(core, request) {
                    if let Some(vault) = items.vaults.first() {
                        break vault.vault_id.clone();
                    }
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            };
            let create = serde_json::from_value(serde_json::json!({
                "type":"createItem","accountId":account_id,"vaultId":vault_id,
                "draft":{"category":"login","data":{"title":"Private bank","url":person.website.clone(),"username":"frieda","password":"never-shown","customFields":[],"tags":[],"totpSecret":"GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ"}}
            })).unwrap();
            ask(create).await.unwrap();
            for draft in [
                serde_json::json!({"category":"credit-card","data":{"title":"Holiday card","cardNumber":"4111111111111111","cvv":"439","expiryDate":"07/28"}}),
                serde_json::json!({"category":"identity","data":{"title":"Shipping address","firstName":"Frieda","lastName":"Fischer","addresses":[{"id":"home","street":"Uferweg 3","city":"Berlin","zip":"10557","country":"DE","state":""}]}}),
                serde_json::json!({"category":"login","data":{"title":"Library","url":"https://library.example","username":"reader","password":"outside-the-page"}}),
            ] {
                let create = serde_json::from_value(serde_json::json!({"type":"createItem","accountId":account_id,"vaultId":vault_id,"draft":draft})).unwrap();
                assert!(matches!(
                    ask(create).await.unwrap(),
                    RuntimeResponse::Accepted { .. }
                ));
            }
            // The shortcut must work for a Login outside the twelve recent rows.
            for index in 0..14 {
                let address = if index == 0 {
                    let mut site = tauri::Url::parse(&person.website).unwrap();
                    site.set_host(Some("older.localhost")).unwrap();
                    site.to_string()
                } else {
                    format!("https://recent-{index}.example")
                };
                let create = serde_json::from_value(serde_json::json!({
                    "type":"createItem","accountId":account_id,"vaultId":vault_id,
                    "draft":{"category":"login","data":{"title":format!("Recent {index}"),"url":address,"username":"older","password":"old-choice"}}
                })).unwrap();
                let RuntimeResponse::Accepted { item_id, .. } = ask(create).await.unwrap() else {
                    panic!()
                };
                ask(RuntimeRequest::NoteItemUsed {
                    account_id: account_id.clone(),
                    item_id,
                })
                .await
                .unwrap();
            }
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
                "close-window" => core.close_desktop_window().await.unwrap(),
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
                "sync" => {
                    ask(RuntimeRequest::NetworkReturned).await.unwrap();
                }
                "pending" => {
                    let request = ObservationRequest::RuntimeStatus {
                        account_id: Some(account_id.clone()),
                    };
                    let Some(RuntimeProjection::RuntimeStatus(status)) = look_at(core, request)
                    else {
                        panic!()
                    };
                    println!("unsent: {}", status.accounts[0].unsent_changes);
                }
                "waiting" | "dismissed" => {
                    tokio::time::timeout(Duration::from_secs(8), async {
                        while browsers.question().is_some() != (order == "waiting") {
                            tokio::time::sleep(Duration::from_millis(20)).await;
                        }
                    })
                    .await
                    .unwrap();
                }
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
                    if let Some(verify) = question.passkey {
                        assert_eq!(verify.account_id, account_id.as_str());
                        assert_eq!(verify.origin, person.website.trim_end_matches('/'));
                    } else {
                        assert!(matches!(
                            question.browser.as_deref(),
                            Some("Google Chrome" | "Chromium")
                        ));
                    }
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
            let is_open = browsers
                .state
                .borrow()
                .accounts
                .iter()
                .any(|(_, access, _)| *access == AccountAccessState::Unlocked);
            println!("{order}: {}", if is_open { "open" } else { "locked" });
        }
    });
}
