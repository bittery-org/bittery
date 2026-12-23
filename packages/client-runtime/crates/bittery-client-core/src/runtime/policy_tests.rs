//! A Server whose Travel policy a test holds back, loses or changes, for the commands of the settings
//! and for an Export that such a change ends.
use super::{operation_fixtures::*, *};
use crate::{http_transport::SerializedHttpExecutor, test_fixtures::TEST_VAULT_ID};
use async_trait::async_trait;
use serde_json::{json, Value};
use tokio::sync::Semaphore;

struct PolicyServer {
    finite: Arc<FakeServer>,
    policy_read: Mutex<Option<Arc<PolicyReadGate>>>,
    policy_settings_response: Mutex<Option<Value>>,
    policy_settings_hold: Mutex<Option<Arc<PolicyReadGate>>>,
    policy_settings_requests: Mutex<Vec<Value>>,
}

struct PolicyReadGate {
    entered: Semaphore,
    release: Semaphore,
    response: Value,
}

#[async_trait]
impl SerializedHttpExecutor for PolicyServer {
    async fn invoke(&self, text: zeroize::Zeroizing<String>) -> Result<String, RuntimeError> {
        let value: Value = serde_json::from_str(&text).unwrap();
        if value["url"].as_str().is_some_and(|url| {
            url.ends_with("/travel-mode/hidden-vaults") || url.ends_with("/travel-mode/enable")
        }) {
            self.policy_settings_requests
                .lock()
                .unwrap()
                .push(value.clone());
            let hold = self.policy_settings_hold.lock().unwrap().clone();
            if let Some(hold) = hold {
                hold.entered.add_permits(1);
                hold.release.acquire().await.unwrap().forget();
                return Ok(hold.response.to_string());
            }
            if let Some(response) = self.policy_settings_response.lock().unwrap().clone() {
                return Ok(response.to_string());
            }
        }
        if value["url"]
            .as_str()
            .is_some_and(|url| url.ends_with("/travel-mode"))
        {
            let gate = self.policy_read.lock().unwrap().clone();
            if let Some(gate) = gate {
                gate.entered.add_permits(1);
                gate.release.acquire().await.unwrap().forget();
                return Ok(gate.response.to_string());
            }
            return Ok(completed(
                200,
                serde_json::to_vec(&json!({
                    "enabled":false,"hiddenVaultIds":[],"enabledAt":null,
                    "updatedAt":"2023-11-14T22:13:20Z"
                }))
                .unwrap(),
            )
            .to_string());
        }
        self.finite.invoke(text).await
    }

    fn cancel(&self, _: &str) {}
}

struct Setup {
    runtime: Arc<Runtime>,
    server: Arc<PolicyServer>,
    account: AccountId,
}

async fn setup() -> Setup {
    let seed = seeded_with_existing_item(true, false).await;
    let server = Arc::new(PolicyServer {
        finite: seed.server,
        policy_read: Mutex::default(),
        policy_settings_response: Mutex::default(),
        policy_settings_hold: Mutex::default(),
        policy_settings_requests: Mutex::default(),
    });
    let runtime = Runtime::with_test_dispatch_environment(
        seed.replica,
        seed.platform,
        server.clone(),
        auth_config(),
        seed.clock,
        seed.timer,
    );
    runtime.replica.load(&seed.account_id).await.unwrap();
    runtime.unlock_account(&seed.account_id).await.unwrap();
    Setup {
        runtime,
        server,
        account: seed.account_id,
    }
}

#[derive(Default)]
struct ItemsSink(Mutex<Vec<RuntimeProjection>>);
impl crate::ObservationSink for ItemsSink {
    fn publish(&self, projection: RuntimeProjection) {
        self.0.lock().unwrap().push(projection);
    }
}

async fn permit(semaphore: &Semaphore) {
    tokio::time::timeout(std::time::Duration::from_secs(2), semaphore.acquire())
        .await
        .unwrap()
        .unwrap()
        .forget();
}

#[path = "travel_command_tests.rs"]
mod travel_commands_test;

#[path = "vault_export_tests.rs"]
mod vault_export;
