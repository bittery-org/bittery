use crate::{
    protocol::Incarnation,
    replica::{
        InMemoryReplica, ReplicaPersistence, ReplicaPersistenceRequest, SerializedReplicaExecutor,
    },
    test_fixtures::{now, personal_vault, rows, test_operation, TEST_VAULT_ID},
    AccountAccessState, AccountId, CustomFieldKind, ItemDraft, LoginItemData, ObservationRequest,
    ObservationSink, RequestCancellation, Runtime, RuntimeError, RuntimeErrorCode,
    RuntimeProjection, RuntimeRequest, RuntimeResponse,
};
use async_trait::async_trait;
use std::{
    future::Future,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Condvar, Mutex,
    },
    task::Wake,
    thread,
};

struct ThreadWake(thread::Thread);

impl Wake for ThreadWake {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

fn block_on_test<F: Future>(future: F) -> F::Output {
    let waker = Arc::new(ThreadWake(thread::current())).into();
    let mut context = std::task::Context::from_waker(&waker);
    let mut future = Box::pin(future);
    loop {
        match future.as_mut().poll(&mut context) {
            std::task::Poll::Ready(value) => return value,
            std::task::Poll::Pending => thread::park(),
        }
    }
}

type Interference =
    dyn Fn(&InMemoryReplica, &ReplicaPersistenceRequest) -> Result<(), RuntimeError> + Send + Sync;

/// The memory store, with a chance to interfere before each call.
struct MemoryExecutor {
    state: InMemoryReplica,
    before: Box<Interference>,
}

impl Default for MemoryExecutor {
    fn default() -> Self {
        Self::with(|_, _| Ok(()))
    }
}

impl MemoryExecutor {
    fn with(
        before: impl Fn(&InMemoryReplica, &ReplicaPersistenceRequest) -> Result<(), RuntimeError>
            + Send
            + Sync
            + 'static,
    ) -> Self {
        Self {
            state: InMemoryReplica::default(),
            before: Box::new(before),
        }
    }

    /// With an Account that has one personal Vault.
    fn seeded(self) -> Self {
        let account_id = AccountId::from("account-1");
        self.state
            .install(
                account_id.clone(),
                "user-1".into(),
                Incarnation::from("incarnation-1"),
            )
            .unwrap();
        seed_vault(&self.state, &account_id);
        self
    }
}

#[async_trait]
impl SerializedReplicaExecutor for MemoryExecutor {
    async fn invoke(&self, request_json: String) -> Result<String, RuntimeError> {
        let request: ReplicaPersistenceRequest = serde_json::from_str(&request_json).unwrap();
        (self.before)(&self.state, &request)?;
        let response = self.state.invoke(request).await?;
        Ok(serde_json::to_string(&response).unwrap())
    }
}

fn seed_vault(replica: &InMemoryReplica, account_id: &AccountId) {
    let user_id = replica.snapshot(account_id).unwrap().user_id;
    replica.seed_cache(
        account_id,
        vec![personal_vault(TEST_VAULT_ID, &user_id)],
        Vec::new(),
    );
}

fn is_commit(request: &ReplicaPersistenceRequest) -> bool {
    matches!(request, ReplicaPersistenceRequest::Commit { .. })
}

/// Another tab accepts work.
fn accept_elsewhere(replica: &InMemoryReplica, name: &str) {
    let work = test_operation(&format!("operation-{name}"), &format!("item-{name}"));
    replica.edit(&AccountId::from("account-1"), |state| {
        state.accept(work.clone()).unwrap();
    });
}

#[derive(Default)]
struct Gate {
    is_open: Mutex<bool>,
    changed: Condvar,
}

impl Gate {
    fn open(&self) {
        *self.is_open.lock().unwrap() = true;
        self.changed.notify_all();
    }

    fn wait(&self) {
        let is_open = self.is_open.lock().unwrap();
        drop(
            self.changed
                .wait_while(is_open, |is_open| !*is_open)
                .unwrap(),
        );
    }
}

#[derive(Default)]
struct ProjectionSink(Mutex<Vec<RuntimeProjection>>);

impl ObservationSink for ProjectionSink {
    fn publish(&self, projection: RuntimeProjection) {
        self.0.lock().unwrap().push(projection);
    }
    fn retract(&self) {}
}

fn installed_runtime() -> (Arc<Runtime>, AccountId, Incarnation) {
    let runtime = Runtime::new();
    let account_id = AccountId::from("account-1");
    let incarnation = Incarnation::from("incarnation-1");
    runtime
        .install_account(account_id.clone(), "user-1".into(), incarnation.clone())
        .unwrap();
    runtime.seed_personal_vault(&account_id);
    (runtime, account_id, incarnation)
}

fn create_request(account_id: AccountId) -> RuntimeRequest {
    RuntimeRequest::CreateItem {
        account_id,
        vault_id: TEST_VAULT_ID.into(),
        draft: ItemDraft::Login(LoginItemData {
            title: "Example".into(),
            url: Some("https://example.test".into()),
            urls: vec![],
            username: Some("person@example.test".into()),
            password: Some("correct horse battery staple".into()),
            password_history: Vec::new(),
            passkeys: Vec::new(),
            notes: Some("private".into()),
            note: None,
            custom_fields: vec![],
            tags: vec![],
            totp_secret: None,
            totp_issuer: None,
            totp_account_name: None,
            totp_algorithm: None,
            totp_digits: None,
            totp_period: None,
        }),
    }
}

#[tokio::test]
async fn replaced_account_restores_signed_out_and_cannot_create_until_unlocked() {
    let executor = Arc::new(MemoryExecutor::default());
    let account_id = AccountId::from("account-restore");
    let first = Runtime::with_serialized_replica_executor(executor.clone());
    first
        .install_or_replace_account(
            account_id.clone(),
            "user-restore".into(),
            Incarnation::from("incarnation-old"),
        )
        .await
        .unwrap();
    seed_vault(&executor.state, &account_id);
    first.replica().load(&account_id).await.unwrap().unwrap();
    first.unlock_account(&account_id).await.unwrap();
    first
        .request(
            create_request(account_id.clone()),
            RequestCancellation::new(),
        )
        .await
        .unwrap();
    first
        .install_or_replace_account(
            account_id.clone(),
            "user-restore".into(),
            Incarnation::from("incarnation-new"),
        )
        .await
        .unwrap();

    let restored = Runtime::with_serialized_replica_executor(executor.clone());
    restored
        .restore_known_accounts(vec![account_id.clone()])
        .await
        .unwrap();
    let snapshot = restored.replica().snapshot(&account_id).unwrap();
    assert_eq!(snapshot.user_id, "user-restore");
    assert_eq!(snapshot.incarnation, Incarnation::from("incarnation-new"));
    assert_eq!(snapshot.operations.len(), 1);
    let status = ProjectionSink::default();
    let status = Arc::new(status);
    let _observation = restored
        .observe(
            ObservationRequest::RuntimeStatus {
                account_id: Some(account_id.clone()),
            },
            status.clone(),
        )
        .unwrap();
    let RuntimeProjection::RuntimeStatus(projected) = status.0.lock().unwrap()[0].clone() else {
        panic!("expected Runtime status projection");
    };
    assert_eq!(projected.accounts[0].access, AccountAccessState::SignedOut);
    let locked_items = restored.observe(
        ObservationRequest::Items {
            account_id: account_id.clone(),
        },
        Arc::new(ProjectionSink::default()),
    );
    assert!(matches!(
        locked_items,
        Err(RuntimeError {
            code: RuntimeErrorCode::AuthenticationRequired,
            ..
        })
    ));
    assert_eq!(
        restored
            .request(
                create_request(account_id.clone()),
                RequestCancellation::new()
            )
            .await
            .unwrap_err()
            .code,
        RuntimeErrorCode::AuthenticationRequired
    );

    // Sign-out is the only thing that refused the request. The replacement left this Device with a
    // cold Replica too, so a real return of access means Sign-in plus Bootstrap; once both are back
    // the identical request is accepted, which is what "until unlocked" has to mean.
    seed_vault(&executor.state, &account_id);
    restored.replica().load(&account_id).await.unwrap().unwrap();
    restored.unlock_account(&account_id).await.unwrap();
    assert!(matches!(
        restored
            .request(
                create_request(account_id.clone()),
                RequestCancellation::new()
            )
            .await
            .unwrap(),
        RuntimeResponse::Accepted { .. }
    ));
    let snapshot = restored.replica().snapshot(&account_id).unwrap();
    // The Operation the replaced Account accepted is still durable beside the new one.
    assert_eq!(snapshot.operations.len(), 2);
}

#[tokio::test]
async fn replacement_starts_a_fresh_lock_epoch_while_replay_preserves_it() {
    let (runtime, account_id, incarnation) = installed_runtime();
    runtime.lock(&account_id).await.unwrap();
    assert_eq!(runtime.lock_epoch(&account_id), Some(1));
    runtime
        .install_or_replace_account(account_id.clone(), "user-1".into(), incarnation)
        .await
        .unwrap();
    assert_eq!(runtime.lock_epoch(&account_id), Some(1));

    runtime
        .install_or_replace_account(
            account_id.clone(),
            "user-1".into(),
            Incarnation::from("replacement-incarnation"),
        )
        .await
        .unwrap();
    assert_eq!(runtime.lock_epoch(&account_id), Some(0));
}

#[tokio::test]
async fn failed_lock_epoch_persistence_stays_locked_until_a_successful_retry() {
    let is_full = Arc::new(AtomicBool::new(false));
    let disk = is_full.clone();
    let executor = MemoryExecutor::with(move |_, request| {
        if is_commit(request) && disk.swap(false, Ordering::SeqCst) {
            return Err(RuntimeError::new(
                RuntimeErrorCode::InvariantViolation,
                "injected lock number persistence failure",
            ));
        }
        Ok(())
    });
    let runtime = Runtime::with_serialized_replica_executor(Arc::new(executor));
    let account_id = AccountId::from("account-1");
    runtime
        .install_or_replace_account(
            account_id.clone(),
            "user-1".into(),
            Incarnation::from("incarnation-1"),
        )
        .await
        .unwrap();
    runtime.unlock_account(&account_id).await.unwrap();

    is_full.store(true, Ordering::SeqCst);
    let error = runtime.lock(&account_id).await.unwrap_err();
    assert_eq!(error.code, RuntimeErrorCode::InvariantViolation);
    assert_eq!(
        runtime.account_access_state(&account_id),
        Some(AccountAccessState::Locked)
    );
    assert_eq!(runtime.lock_epoch(&account_id), Some(0));

    runtime.lock(&account_id).await.unwrap();
    assert_eq!(runtime.lock_epoch(&account_id), Some(1));
    runtime.unlock_account(&account_id).await.unwrap();
}

#[test]
fn work_started_before_another_runtime_locks_is_fenced_without_plaintext_publication() {
    let (reached, released) = (Arc::new(Gate::default()), Arc::new(Gate::default()));
    let is_armed = Arc::new(AtomicBool::new(false));
    let executor = {
        let (reached, released) = (reached.clone(), released.clone());
        let is_armed = is_armed.clone();
        Arc::new(MemoryExecutor::with(move |_, request| {
            if is_commit(request) && is_armed.swap(false, Ordering::SeqCst) {
                reached.open();
                released.wait();
            }
            Ok(())
        }))
    };
    let account_id = AccountId::from("account-1");
    let first = Runtime::with_serialized_replica_executor(executor.clone());
    block_on_test(first.install_or_replace_account(
        account_id.clone(),
        "user-1".into(),
        Incarnation::from("incarnation-1"),
    ))
    .unwrap();
    seed_vault(&executor.state, &account_id);
    block_on_test(first.replica().load(&account_id))
        .unwrap()
        .unwrap();
    block_on_test(first.unlock_account(&account_id)).unwrap();
    let items = Arc::new(ProjectionSink::default());
    let _observation = first
        .observe(
            ObservationRequest::Items {
                account_id: account_id.clone(),
            },
            items.clone(),
        )
        .unwrap();

    let second = Runtime::with_serialized_replica_executor(executor.clone());
    block_on_test(second.restore_known_accounts(vec![account_id.clone()])).unwrap();
    is_armed.store(true, Ordering::SeqCst);
    let request_runtime = first.clone();
    let request_account = account_id.clone();
    let request_thread = thread::spawn(move || {
        block_on_test(
            request_runtime.request(create_request(request_account), RequestCancellation::new()),
        )
    });
    reached.wait();

    block_on_test(second.lock(&account_id)).unwrap();
    released.open();
    let error = request_thread.join().unwrap().unwrap_err();
    assert_eq!(error.code, RuntimeErrorCode::AuthenticationRequired);
    assert_eq!(
        first.account_access_state(&account_id),
        Some(AccountAccessState::Locked)
    );
    assert_eq!(first.lock_epoch(&account_id), Some(1));

    let restarted = Runtime::with_serialized_replica_executor(executor);
    block_on_test(restarted.restore_known_accounts(vec![account_id.clone()])).unwrap();
    let snapshot = restarted.replica().snapshot(&account_id).unwrap();
    assert_eq!(snapshot.lock_epoch, 1);
    assert!(snapshot.operations.is_empty());
    let delivered = items.0.lock().unwrap();
    assert_eq!(delivered.len(), 1);
    let RuntimeProjection::Items(projected) = &delivered[0] else {
        panic!("expected Items projection");
    };
    assert!(projected.items.is_empty());
}

#[tokio::test]
async fn runtime_status_projects_unlocked_and_locked_as_closed_states() {
    let (runtime, account_id, _) = installed_runtime();
    let status = Arc::new(ProjectionSink::default());
    let _observation = runtime
        .observe(
            ObservationRequest::RuntimeStatus {
                account_id: Some(account_id.clone()),
            },
            status.clone(),
        )
        .unwrap();
    runtime.lock(&account_id).await.unwrap();
    let projections = status.0.lock().unwrap();
    let states: Vec<_> = projections
        .iter()
        .map(|projection| {
            let RuntimeProjection::RuntimeStatus(status) = projection else {
                panic!("expected Runtime status projection");
            };
            status.accounts[0].access
        })
        .collect();
    assert_eq!(
        states,
        vec![AccountAccessState::Unlocked, AccountAccessState::Locked]
    );
}

#[tokio::test]
async fn an_unlock_delivers_the_items_again() {
    let (runtime, account_id, _) = installed_runtime();
    let items = Arc::new(ProjectionSink::default());
    let _observation = runtime
        .observe(
            ObservationRequest::Items {
                account_id: account_id.clone(),
            },
            items.clone(),
        )
        .unwrap();
    runtime.lock(&account_id).await.unwrap();
    runtime.unlock_account(&account_id).await.unwrap();
    runtime.publish_all();
    let revisions: Vec<_> = items
        .0
        .lock()
        .unwrap()
        .iter()
        .map(RuntimeProjection::revision)
        .collect();
    assert_eq!(revisions.len(), 2);
}

#[tokio::test]
async fn durable_stale_keeps_rereading_and_recomputing_while_revisions_advance() {
    let commits = Arc::new(AtomicUsize::new(0));
    let requested = commits.clone();
    let executor = MemoryExecutor::with(move |state, request| {
        if is_commit(request) {
            let count = requested.fetch_add(1, Ordering::SeqCst);
            if count < 9 {
                accept_elsewhere(state, &count.to_string());
            }
        }
        Ok(())
    });
    let runtime = Runtime::with_serialized_replica_executor(Arc::new(executor.seeded()));
    let account_id = AccountId::from("account-1");
    runtime.replica().load(&account_id).await.unwrap().unwrap();
    runtime.unlock_account(&account_id).await.unwrap();

    let response = runtime
        .request(
            create_request(account_id.clone()),
            RequestCancellation::new(),
        )
        .await
        .unwrap();

    assert!(matches!(response, crate::RuntimeResponse::Accepted { .. }));
    assert_eq!(commits.load(Ordering::SeqCst), 10);
    let snapshot = runtime.replica().snapshot(&account_id).unwrap();
    assert_eq!(snapshot.operations.len(), 10);
}

#[tokio::test]
async fn durable_missing_clears_the_cache_and_returns_account_missing() {
    let executor = MemoryExecutor::with(|state, request| {
        if is_commit(request) {
            let account_id = AccountId::from("account-1");
            now(state.invoke(ReplicaPersistenceRequest::DeleteAccount { account_id })).unwrap();
        }
        Ok(())
    });
    let runtime = Runtime::with_serialized_replica_executor(Arc::new(executor.seeded()));
    let account_id = AccountId::from("account-1");
    runtime.replica().load(&account_id).await.unwrap().unwrap();
    runtime.unlock_account(&account_id).await.unwrap();

    let error = runtime
        .request(
            create_request(account_id.clone()),
            RequestCancellation::new(),
        )
        .await
        .unwrap_err();

    assert_eq!(error.code, RuntimeErrorCode::AccountMissing);
    assert!(runtime.replica().snapshot(&account_id).is_none());
}

#[tokio::test]
async fn plaintext_is_redacted_and_never_enters_replica_records() {
    let (runtime, account_id, _incarnation) = installed_runtime();
    let request = create_request(account_id.clone());
    let debug = format!("{request:?}");
    assert!(!debug.contains("correct horse"));
    assert!(!debug.contains("person@example"));
    let sign_in = RuntimeRequest::SignIn {
        server_url: "https://server.test".into(),
        email: "person@example.test".into(),
        master_password: "UNIQUE_MASTER_PASSWORD".into(),
        secret_key: "UNIQUE_SECRET_KEY".into(),
        insecure_transport_confirmed: false,
    };
    let sign_in_debug = format!("{sign_in:?}");
    assert!(!sign_in_debug.contains("UNIQUE_MASTER_PASSWORD"));
    assert!(!sign_in_debug.contains("UNIQUE_SECRET_KEY"));
    let quick_unlock = RuntimeRequest::QuickUnlock {
        account_id: account_id.clone(),
        master_password: "UNIQUE_QUICK_UNLOCK_PASSWORD".into(),
    };
    let quick_unlock_debug = format!("{quick_unlock:?}");
    assert!(quick_unlock_debug.contains("account-1"));
    assert!(!quick_unlock_debug.contains("UNIQUE_QUICK_UNLOCK_PASSWORD"));
    assert_eq!(quick_unlock.account_id(), Some(&account_id));

    runtime
        .request(request, RequestCancellation::new())
        .await
        .unwrap();
    let stored = runtime.replica().snapshot(&account_id).unwrap();
    let serialized = serde_json::to_string(&rows(&stored.operations)).unwrap();
    assert!(!serialized.contains("correct horse"));
    assert!(!serialized.contains("person@example"));
}

#[test]
fn login_draft_and_runtime_wire_match_the_existing_camel_case_subset() {
    let draft: ItemDraft = serde_json::from_value(serde_json::json!({
        "category": "login",
        "data": {
            "title": "Example",
            "customFields": [{
                "id": "field-1",
                "label": "PIN",
                "value": "1234",
                "type": "password"
            }]
        }
    }))
    .unwrap();
    let ItemDraft::Login(login) = &draft else {
        panic!("expected Login")
    };
    assert_eq!(login.url, None);
    assert_eq!(login.custom_fields[0].field_type, CustomFieldKind::Password);

    let wire = serde_json::to_value(RuntimeRequest::CreateItem {
        account_id: AccountId::from("account-1"),
        vault_id: "vault-1".into(),
        draft,
    })
    .unwrap();
    assert_eq!(wire["type"], "createItem");
    assert_eq!(wire["accountId"], "account-1");
    assert_eq!(wire["vaultId"], "vault-1");
    assert_eq!(wire["draft"]["data"]["customFields"][0]["type"], "password");
    assert_eq!(wire["draft"]["category"], "login");
    assert!(wire.get("account_id").is_none());

    let quick_unlock = serde_json::to_value(RuntimeRequest::QuickUnlock {
        account_id: AccountId::from("account-1"),
        master_password: "secret".into(),
    })
    .unwrap();
    assert_eq!(quick_unlock["type"], "quickUnlock");
    assert_eq!(quick_unlock["accountId"], "account-1");
    assert_eq!(quick_unlock["masterPassword"], "secret");
}

#[test]
fn all_item_categories_round_trip_every_existing_plaintext_field_and_fail_closed() {
    use crate::{
        Address, AuthenticatorItemData, CreditCardItemData, IdentityItemData, Passkey,
        PasskeyStatus, PasskeyStatusReason, PasswordHistoryEntry, PhoneNumber, SecureNoteItemData,
        TotpAlgorithm, TotpDigits,
    };
    let drafts = vec![
        ItemDraft::Login(LoginItemData {
            title: "login-title".into(),
            url: Some("https://primary.test".into()),
            urls: vec!["https://secondary.test".into()],
            username: Some("login-user".into()),
            password: Some("login-password".into()),
            password_history: vec![PasswordHistoryEntry {
                password: "old-password".into(),
                changed_at: "2026-01-02T03:04:05Z".into(),
            }],
            passkeys: vec![Passkey {
                credential_id: "credential".into(),
                rp_id: "rp.test".into(),
                rp_name: "RP".into(),
                user_handle: "handle".into(),
                user_name: "name".into(),
                user_display_name: "display".into(),
                private_key: "private".into(),
                public_key: "public".into(),
                algorithm: -7,
                sign_count: 9,
                transports: vec!["internal".into()],
                created_at: "2026-01-01T00:00:00Z".into(),
                last_used_at: Some("2026-01-02T00:00:00Z".into()),
                status: Some(PasskeyStatus::Suspect),
                status_reason: Some(PasskeyStatusReason::SigningError),
                status_updated_at: Some("2026-01-03T00:00:00Z".into()),
            }],
            notes: Some("login-notes".into()),
            note: Some("legacy-note".into()),
            custom_fields: vec![crate::CustomField {
                id: "custom".into(),
                label: "Custom".into(),
                value: "custom-value".into(),
                field_type: CustomFieldKind::Password,
            }],
            tags: vec!["login-tag".into()],
            totp_secret: Some("LOGIN-TOTP".into()),
            totp_issuer: Some("Login issuer".into()),
            totp_account_name: Some("Login account".into()),
            totp_algorithm: Some(TotpAlgorithm::Sha512),
            totp_digits: Some(TotpDigits::Eight),
            totp_period: Some(45),
        }),
        ItemDraft::SecureNote(SecureNoteItemData {
            title: "note-title".into(),
            note: "secure body".into(),
            notes: Some("provider-note".into()),
            custom_fields: vec![crate::CustomField {
                id: "note-custom".into(),
                label: "Note custom".into(),
                value: "note-custom-value".into(),
                field_type: CustomFieldKind::Text,
            }],
            tags: vec!["note-tag".into()],
        }),
        ItemDraft::CreditCard(CreditCardItemData {
            title: "card-title".into(),
            cardholder_name: Some("Holder".into()),
            card_number: Some("4111111111111111".into()),
            cvv: Some("123".into()),
            pin: Some("4711".into()),
            expiry_date: Some("12/30".into()),
            billing_address: Some("Billing".into()),
            notes: Some("card-notes".into()),
            custom_fields: vec![crate::CustomField {
                id: "card-custom".into(),
                label: "Card custom".into(),
                value: "card-custom-value".into(),
                field_type: CustomFieldKind::Password,
            }],
            totp_secret: Some("CARD-TOTP".into()),
            totp_issuer: Some("Card issuer".into()),
            totp_account_name: Some("Card account".into()),
            totp_algorithm: Some(TotpAlgorithm::Sha1),
            totp_digits: Some(TotpDigits::Six),
            totp_period: Some(30),
            tags: vec!["card-tag".into()],
        }),
        ItemDraft::Identity(IdentityItemData {
            title: "identity-title".into(),
            first_name: Some("First".into()),
            middle_name: Some("Middle".into()),
            last_name: Some("Last".into()),
            email: Some("identity@example.test".into()),
            addresses: vec![Address {
                id: "address".into(),
                street: "Street".into(),
                city: "City".into(),
                state: "State".into(),
                zip: "12345".into(),
                country: "Country".into(),
            }],
            phone_numbers: vec![PhoneNumber {
                id: "phone".into(),
                label: "Mobile".into(),
                number: "+49123".into(),
            }],
            ssn: Some("ssn".into()),
            passport_number: Some("passport".into()),
            drivers_license: Some("license".into()),
            identity_card_number: Some("L01X00T47".into()),
            date_of_birth: Some("2000-01-01".into()),
            notes: Some("identity-notes".into()),
            custom_fields: vec![crate::CustomField {
                id: "identity-custom".into(),
                label: "Identity custom".into(),
                value: "identity-custom-value".into(),
                field_type: CustomFieldKind::Email,
            }],
            totp_secret: Some("IDENTITY-TOTP".into()),
            totp_issuer: Some("Identity issuer".into()),
            totp_account_name: Some("Identity account".into()),
            totp_algorithm: Some(TotpAlgorithm::Sha512),
            totp_digits: Some(TotpDigits::Eight),
            totp_period: Some(90),
            tags: vec!["identity-tag".into()],
        }),
        ItemDraft::Authenticator(AuthenticatorItemData {
            title: "auth-title".into(),
            totp_secret: "AUTH-TOTP".into(),
            totp_issuer: Some("Issuer".into()),
            totp_account_name: Some("Account".into()),
            totp_algorithm: Some(TotpAlgorithm::Sha256),
            totp_digits: Some(TotpDigits::Seven),
            totp_period: Some(60),
            linked_item_id: Some("linked-login".into()),
            notes: Some("auth-notes".into()),
            custom_fields: vec![crate::CustomField {
                id: "auth-custom".into(),
                label: "Auth custom".into(),
                value: "auth-custom-value".into(),
                field_type: CustomFieldKind::Url,
            }],
            tags: vec!["auth-tag".into()],
        }),
    ];
    for draft in drafts {
        let encoded = serde_json::to_value(&draft).unwrap();
        assert_eq!(serde_json::from_value::<ItemDraft>(encoded).unwrap(), draft);
        let debug = format!("{draft:?}");
        assert!(debug.contains("[redacted]"));
        for secret in [
            "login-password",
            "old-password",
            "private",
            "secure body",
            "4111111111111111",
            "ssn",
            "AUTH-TOTP",
        ] {
            assert!(!debug.contains(secret));
        }
    }
    assert!(serde_json::from_value::<ItemDraft>(serde_json::json!({
        "category": "secure-note", "data": { "title": "x", "note": "y", "password": "wrong-category" }
    })).is_err());
    assert!(serde_json::from_value::<ItemDraft>(serde_json::json!({
        "category": "login", "data": { "title": "x", "cardNumber": "wrong-category" }
    }))
    .is_err());
    assert!(serde_json::from_value::<ItemDraft>(serde_json::json!({
        "category": "login",
        "data": {
            "title": "x",
            "customFields": [{
                "id": "field-1",
                "label": "PIN",
                "value": "1234",
                "type": "password",
                "foreignAuthority": "must-not-be-ignored"
            }]
        }
    }))
    .is_err());
    assert!(serde_json::from_value::<ItemDraft>(serde_json::json!({
        "category": "totp", "data": { "title": "x", "totpSecret": "secret" }
    }))
    .is_err());
}
