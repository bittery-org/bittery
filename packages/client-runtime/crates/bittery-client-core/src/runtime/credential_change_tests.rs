//! Changes to an Account's credentials through `Runtime::request`, against the fake Server of the
//! signup tests. It checks real SRP proofs, ends Sessions and compares the Vault keys it is sent.
use super::*;
use crate::{AccountKeyKind, CredentialChange};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};

const NEW_EMAIL: &str = "alice@new.example.com";
const CHANGED: RuntimeResponse = RuntimeResponse::CredentialsChanged { unlocked: true };

/// What signs in after a change.
#[derive(Clone)]
struct Person {
    email: String,
    password: String,
    secret_key: String,
}

impl Person {
    fn new(kit: &Kit) -> Self {
        Self {
            email: EMAIL.into(),
            password: PASSWORD.into(),
            secret_key: kit.secret_key.clone(),
        }
    }

    fn master_unlock_key(&self, server: &SetupServer) -> [u8; 32] {
        open_keys(
            &server.user(),
            &self.email,
            &self.password,
            &self.secret_key,
        )
    }

    async fn sign_in(
        &self,
        server: &Arc<SetupServer>,
    ) -> Result<(Device, AccountId), RuntimeError> {
        let device = Device::new(server).await;
        let signed_in = device
            .request(RuntimeRequest::SignIn {
                server_url: "https://vault.example.com".into(),
                email: self.email.clone(),
                master_password: self.password.clone(),
                secret_key: self.secret_key.clone(),
                insecure_transport_confirmed: false,
            })
            .await?;
        let RuntimeResponse::SignedIn { account_id, .. } = signed_in else {
            panic!("a sign-in must answer with the Account")
        };
        Ok((device, account_id))
    }
}

impl SetupServer {
    /// A Login in the first Vault, a Vault whose key was replaced, and one that somebody else owns.
    fn fill(&self, person: &Person) {
        let master_unlock_key = person.master_unlock_key(self);
        let mut state = self.state.lock().unwrap();
        let user = state.users.values_mut().next().unwrap();
        let (vault_id, wrapped, _) = user.vault_keys[0].clone();
        let context = VaultKeyWrapContext::new(&vault_id, &user.id, 1);
        let vault_key = decrypt_vault_key_with_muk(&wrapped, &master_unlock_key, &context).unwrap();
        let sealed = encrypt_with_aad(
            &json!({ "title": "Bank", "username": "alice", "password": "item-secret" }).to_string(),
            &vault_key,
            &AadContext {
                vault_id: vault_id.clone(),
                entity_id: "item-1".into(),
                entity_type: "item".into(),
                version: 1,
                user_id: user.id.clone(),
            },
        )
        .unwrap();
        let rotated = encrypt_vault_key_with_muk(
            &generate_encryption_key(),
            &master_unlock_key,
            &VaultKeyWrapContext::new(ROTATED_VAULT, &user.id, 4),
        );
        user.vault_keys
            .push((ROTATED_VAULT.into(), rotated.unwrap(), 4));
        user.vault_keys
            .push((SHARED_VAULT.into(), "sealed-for-the-public-key".into(), 9));
        let item = json!({
            "attachments": [], "category": "login", "createdAt": "2026-08-23T00:00:00Z",
            "deletedAt": null, "encryptedByUserId": user.id, "encryptedData": sealed.ciphertext,
            "encryptionAlgorithm": sealed.algorithm, "encryptionIv": sealed.iv,
            "encryptionVersion": 1, "favorite": false, "id": "item-1", "lastModifiedBy": user.id,
            "inVaultSince": "2026-08-23T00:00:00Z",
            "updatedAt": "2026-08-23T00:00:00Z", "vaultId": vault_id, "version": 1
        });
        state.items = vec![item];
    }

    fn create_vaults_meanwhile(&self, person: &Person, count: usize) {
        let master_unlock_key = person.master_unlock_key(self);
        let user_id = self.user().id;
        self.state.lock().unwrap().vaults_created_meanwhile = (0..count)
            .map(|index| {
                let id = format!("meanwhile-{index}");
                let wrapped = encrypt_vault_key_with_muk(
                    &generate_encryption_key(),
                    &master_unlock_key,
                    &VaultKeyWrapContext::new(&id, &user_id, 1),
                );
                (id, wrapped.unwrap(), 1)
            })
            .collect();
    }

    fn submissions(&self) -> usize {
        let state = self.state.lock().unwrap();
        let changes = state.requests.iter();
        changes
            .filter(|(path, _)| path.starts_with("users/me/"))
            .count()
    }
}

/// An unlocked Account with content.
async fn open_account() -> (Arc<SetupServer>, Device, AccountId, Kit, Person) {
    let server = SetupServer::new();
    let (_, kit, _) = Device::signed_up(&server).await;
    let person = Person::new(&kit);
    server.fill(&person);
    let (device, account_id) = person.sign_in(&server).await.unwrap();
    assert_eq!(items(&device.runtime, &account_id).len(), 1);
    (server, device, account_id, kit, person)
}

impl Device {
    pub(super) async fn recheck(&self) {
        self.request(RuntimeRequest::RecheckDevice).await.unwrap();
    }

    async fn new_key(&self, account_id: &AccountId, kind: AccountKeyKind) -> String {
        let prepared = self
            .request(RuntimeRequest::PrepareAccountKey {
                account_id: account_id.clone(),
                current_master_password: PASSWORD.into(),
                kind,
            })
            .await;
        let RuntimeResponse::AccountKeyPrepared { key, kit } = prepared.unwrap() else {
            panic!("the key must be answered")
        };
        let whole = "https://vault.example.com/open#k7qm-x2pd-9rtw-h4vz-c3nb";
        assert_eq!(kit.server_url, whole, "whoever has only the kit gets in");
        key.to_string()
    }

    async fn change(
        &self,
        account_id: &AccountId,
        current_master_password: &str,
        change: CredentialChange,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.request(RuntimeRequest::ChangeCredentials {
            account_id: account_id.clone(),
            current_master_password: current_master_password.into(),
            change,
        })
        .await
    }

    async fn quick_unlock(
        &self,
        account_id: &AccountId,
        password: &str,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.request(RuntimeRequest::QuickUnlock {
            account_id: account_id.clone(),
            master_password: password.into(),
        })
        .await
    }

    pub(super) async fn lock(&self, account_id: &AccountId) {
        self.request(RuntimeRequest::Lock {
            account_id: account_id.clone(),
        })
        .await
        .unwrap();
    }

    /// The three changes that replace the master unlock key, with what signs in after each.
    async fn replacing_changes(
        &self,
        account_id: &AccountId,
        person: &Person,
        index: usize,
    ) -> (CredentialChange, Person) {
        let mut after = person.clone();
        let change = match index {
            0 => {
                after.password = NEW_PASSWORD.into();
                CredentialChange::MasterPassword {
                    new_master_password: NEW_PASSWORD.into(),
                }
            }
            1 => {
                after.email = NEW_EMAIL.into();
                CredentialChange::Email {
                    new_email: " Alice@New.Example.com ".into(),
                    code: None,
                }
            }
            _ => {
                after.secret_key = self.new_key(account_id, AccountKeyKind::SecretKey).await;
                CredentialChange::SecretKey
            }
        };
        (change, after)
    }
}

#[tokio::test]
async fn a_change_replaces_the_credentials_and_keeps_the_account_open() {
    for index in 0..3 {
        let (server, device, account_id, _, before) = open_account().await;
        let incarnation = device
            .runtime
            .require_snapshot(&account_id)
            .unwrap()
            .incarnation
            .clone();
        let (change, after) = device.replacing_changes(&account_id, &before, index).await;

        let changed = device.change(&account_id, PASSWORD, change).await.unwrap();

        assert_eq!(changed, CHANGED);
        assert_eq!(server.submissions(), 1);
        after.master_unlock_key(&server);
        assert_eq!(server.user().vault_keys[2].1, "sealed-for-the-public-key");
        assert!(server.user().encrypted_master_key.is_empty());
        let status = runtime_status(&device.runtime);
        assert_eq!(status.accounts[0].access, AccountAccessState::Unlocked);
        let identity = status.accounts[0].display_identity.clone().unwrap();
        assert_eq!(identity.email, after.email);
        assert_eq!(items(&device.runtime, &account_id).len(), 1);
        let snapshot = device.runtime.require_snapshot(&account_id).unwrap();
        assert_eq!(snapshot.incarnation, incarnation);

        // This Device opens again with the master password alone, a new one with everything.
        device.lock(&account_id).await;
        device
            .quick_unlock(&account_id, &after.password)
            .await
            .unwrap();
        assert_eq!(items(&device.runtime, &account_id).len(), 1);
        let rejected = before.sign_in(&server).await.err().unwrap();
        assert_eq!(rejected.code, RuntimeErrorCode::CredentialsRejected);
        let (other, other_account) = after.sign_in(&server).await.unwrap();
        assert_eq!(items(&other.runtime, &other_account).len(), 1);
    }
}

/// The code comes by mail after the master password was checked. A wrong one changes nothing, and the
/// right one still works afterwards.
#[tokio::test]
async fn a_new_email_address_needs_the_code_that_was_sent_to_it() {
    let (server, device, account_id, _, before) = open_account().await;
    server.state.lock().unwrap().mail = Some(HashMap::new());
    let prepare = async |password: &str| {
        device
            .request(RuntimeRequest::PrepareEmailChange {
                account_id: account_id.clone(),
                current_master_password: password.into(),
                new_email: " Alice@New.Example.com ".into(),
            })
            .await
    };
    let change = async |code: &str| {
        let change = CredentialChange::Email {
            new_email: NEW_EMAIL.into(),
            code: Some(code.into()),
        };
        device.change(&account_id, PASSWORD, change).await
    };

    let rejected = prepare("not the password").await.unwrap_err();
    assert_eq!(rejected.code, RuntimeErrorCode::CredentialsRejected);
    assert!(server.sent("users/me/email-change-codes").is_empty());
    assert_eq!(
        prepare(PASSWORD).await.unwrap(),
        RuntimeResponse::EmailChangePrepared {
            code_required: true
        }
    );
    assert_eq!(
        server.sent("users/me/email-change-codes"),
        [json!({ "newEmail": NEW_EMAIL })]
    );

    let refused = change("000000").await.unwrap_err();
    assert_eq!(refused.code, RuntimeErrorCode::AuthenticationUnavailable);
    let status = runtime_status(&device.runtime);
    assert_eq!(status.accounts[0].access, AccountAccessState::Unlocked);
    before.master_unlock_key(&server);

    assert_eq!(change(CODE).await.unwrap(), CHANGED);
    let after = Person {
        email: NEW_EMAIL.into(),
        ..before
    };
    after.sign_in(&server).await.unwrap();
}

#[tokio::test]
async fn a_new_recovery_key_replaces_only_the_old_one() {
    let (server, device, account_id, kit, person) = open_account().await;
    let before = server.user();
    let recovery_key = device
        .new_key(&account_id, AccountKeyKind::RecoveryKey)
        .await;
    assert_eq!(
        server.user().encrypted_master_key,
        before.encrypted_master_key
    );

    let changed = device
        .change(&account_id, PASSWORD, CredentialChange::RecoveryKey)
        .await;

    assert_eq!(changed.unwrap(), CHANGED);
    let user = server.user();
    assert_eq!(user.srp_verifier, before.srp_verifier);
    assert_eq!(user.vault_keys, before.vault_keys);
    let sealed: EncryptedData = serde_json::from_str(&user.encrypted_master_key).unwrap();
    assert!(decrypt_master_key(&sealed, &kit.recovery_key, EMAIL).is_err());
    open_as_the_person(
        &user,
        PASSWORD,
        &Kit {
            secret_key: person.secret_key,
            recovery_key,
        },
    );
    assert_eq!(items(&device.runtime, &account_id).len(), 1);
}

#[tokio::test]
async fn a_wrong_master_password_changes_nothing() {
    let (server, device, account_id, _, person) = open_account().await;
    let before = server.user();
    let rejected = device
        .request(RuntimeRequest::PrepareAccountKey {
            account_id: account_id.clone(),
            current_master_password: "wrong".into(),
            kind: AccountKeyKind::SecretKey,
        })
        .await;
    assert_eq!(
        rejected.unwrap_err().code,
        RuntimeErrorCode::CredentialsRejected
    );
    for index in 0..3 {
        let (change, _) = device.replacing_changes(&account_id, &person, index).await;
        let rejected = device.change(&account_id, "wrong", change).await;
        assert_eq!(
            rejected.unwrap_err().code,
            RuntimeErrorCode::CredentialsRejected
        );
    }
    device
        .new_key(&account_id, AccountKeyKind::RecoveryKey)
        .await;
    let rejected = device
        .change(&account_id, "wrong", CredentialChange::RecoveryKey)
        .await;
    assert_eq!(
        rejected.unwrap_err().code,
        RuntimeErrorCode::CredentialsRejected
    );

    assert_eq!(server.submissions(), 0);
    assert_eq!(server.user().srp_verifier, before.srp_verifier);
    assert_eq!(items(&device.runtime, &account_id).len(), 1);
}

#[tokio::test]
async fn a_lost_reply_is_settled_by_signing_in() {
    for (index, fate, expected) in [
        (0, Fate::AppliedReplyLost, None),
        (1, Fate::AppliedReplyLost, None),
        (2, Fate::AppliedReplyLost, None),
        (0, Fate::DeliveredTwice, None),
        (0, Fate::NeverArrived, Some(RuntimeErrorCode::NotApplied)),
        (1, Fate::NeverArrived, Some(RuntimeErrorCode::NotApplied)),
        (2, Fate::NeverArrived, Some(RuntimeErrorCode::NotApplied)),
        (
            0,
            Fate::AppliedThenOffline,
            Some(RuntimeErrorCode::OutcomeUnknown),
        ),
        (
            2,
            Fate::AppliedThenOffline,
            Some(RuntimeErrorCode::OutcomeUnknown),
        ),
    ] {
        let (server, device, account_id, _, before) = open_account().await;
        let (change, after) = device.replacing_changes(&account_id, &before, index).await;
        server.next_submission(fate);

        let result = device.change(&account_id, PASSWORD, change.clone()).await;

        assert_eq!(result.as_ref().err().map(|error| error.code), expected);
        if fate == Fate::NeverArrived {
            before.master_unlock_key(&server);
        }
        if expected.is_some() {
            // The Account stays open, and the same change can be repeated in both cases.
            assert_eq!(device.access(), [AccountAccessState::Unlocked]);
            server.set_offline(false);
            let repeated = device.change(&account_id, PASSWORD, change).await;
            assert_eq!(repeated.unwrap(), CHANGED);
        }
        after.master_unlock_key(&server);
        assert_eq!(items(&device.runtime, &account_id).len(), 1);
    }
}

/// The Server confirmed the change, so this Device must not go on with the old credentials.
#[tokio::test]
async fn a_change_that_cannot_open_the_account_ends_in_a_quick_unlock() {
    for index in 0..3 {
        let (server, device, account_id, _, before) = open_account().await;
        let (change, after) = device.replacing_changes(&account_id, &before, index).await;
        server.next_submission(Fate::AnsweredThenOffline);

        let changed = device.change(&account_id, PASSWORD, change).await.unwrap();

        assert_eq!(
            changed,
            RuntimeResponse::CredentialsChanged { unlocked: false }
        );
        assert_eq!(device.access(), [AccountAccessState::Locked]);
        server.set_offline(false);
        device
            .quick_unlock(&account_id, &after.password)
            .await
            .unwrap();
        assert_eq!(items(&device.runtime, &account_id).len(), 1);
    }
}

#[tokio::test]
async fn a_vault_created_during_a_recovery_stays_readable() {
    let (server, _, _, kit, person) = open_account().await;
    server.create_vaults_meanwhile(&person, 1);
    let device = Device::new(&server).await;
    device.verify(CODE).await;
    let new = device.prepare_recovery(&kit).await;
    device.recover().await.unwrap();
    assert_eq!(server.user().vault_keys.len(), 4);
    let recovered = Person {
        password: NEW_PASSWORD.into(),
        secret_key: new.secret_key,
        ..person
    };
    recovered.master_unlock_key(&server);
}

#[tokio::test]
async fn a_lost_reply_to_a_new_recovery_key_is_settled_by_storing_it_again() {
    for (fate, expected) in [
        (Fate::AppliedReplyLost, None),
        (Fate::NeverArrived, None),
        (
            Fate::AppliedThenOffline,
            Some(RuntimeErrorCode::OutcomeUnknown),
        ),
    ] {
        let (server, device, account_id, kit, _) = open_account().await;
        let recovery_key = device
            .new_key(&account_id, AccountKeyKind::RecoveryKey)
            .await;
        server.next_submission(fate);
        let change = || device.change(&account_id, PASSWORD, CredentialChange::RecoveryKey);

        let result = change().await;

        assert_eq!(result.as_ref().err().map(|error| error.code), expected);
        if expected.is_some() {
            server.set_offline(false);
            assert_eq!(change().await.unwrap(), CHANGED);
        }
        let secret_key = kit.secret_key;
        open_as_the_person(
            &server.user(),
            PASSWORD,
            &Kit {
                secret_key,
                recovery_key,
            },
        );
    }
}

#[tokio::test]
async fn a_vault_created_during_the_change_stays_readable() {
    for index in 0..3 {
        let (server, device, account_id, _, before) = open_account().await;
        let (change, after) = device.replacing_changes(&account_id, &before, index).await;
        server.create_vaults_meanwhile(&before, 1);

        let changed = device.change(&account_id, PASSWORD, change).await.unwrap();

        assert_eq!(changed, CHANGED);
        assert_eq!(server.submissions(), 2);
        assert_eq!(server.user().vault_keys.len(), 4);
        // Opens every Vault key, the new one included.
        after.master_unlock_key(&server);
    }
}

#[tokio::test]
async fn a_change_signs_in_again_once_when_the_server_asks_for_it() {
    for (old_sign_ins, expected) in [(1, None), (2, Some(RuntimeErrorCode::NotApplied))] {
        for index in 0..4 {
            let (server, device, account_id, _, person) = open_account().await;
            let change = if index == 3 {
                device
                    .new_key(&account_id, AccountKeyKind::RecoveryKey)
                    .await;
                CredentialChange::RecoveryKey
            } else {
                device
                    .replacing_changes(&account_id, &person, index)
                    .await
                    .0
            };
            let before = server.user();
            server.state.lock().unwrap().old_sign_ins = old_sign_ins;

            let result = device.change(&account_id, PASSWORD, change).await;

            assert_eq!(result.err().map(|error| error.code), expected);
            assert_eq!(server.submissions(), 2);
            let after = server.user();
            let changed = after.srp_verifier != before.srp_verifier
                || after.encrypted_master_key != before.encrypted_master_key;
            assert_eq!(changed, expected.is_none());
            assert_eq!(items(&device.runtime, &account_id).len(), 1);
        }
    }
}

#[tokio::test]
async fn a_change_gives_up_when_the_vault_keys_keep_changing() {
    let (server, device, account_id, _, person) = open_account().await;
    server.create_vaults_meanwhile(&person, 3);
    let (change, _) = device.replacing_changes(&account_id, &person, 0).await;

    let error = device.change(&account_id, PASSWORD, change).await;

    assert_eq!(error.unwrap_err().team_page_problem.unwrap().status, 409);
    assert_eq!(server.submissions(), 3);
    person.master_unlock_key(&server);
    assert_eq!(device.access(), [AccountAccessState::Unlocked]);
}

/// The person changed the credentials here, or on another device and then unlocked here.
#[tokio::test]
async fn unsent_changes_survive_and_a_waiting_vault_opens_with_the_new_credentials() {
    for (index, changed_here) in [(0, true), (1, true), (2, true), (0, false)] {
        let (server, device, account_id, _, before) = open_account().await;
        let old = device.create_vault(&account_id).await;
        let edit = crate::test_fixtures::test_operation("offline-edit", "item-1");
        device.runtime.edit_account(&account_id, |state| {
            state.accept(edit.clone()).unwrap();
        });
        let waiting = device.runtime.require_snapshot(&account_id).unwrap();
        let edit = waiting.operation("offline-edit").unwrap().clone();

        let (change, after) = device.replacing_changes(&account_id, &before, index).await;
        if changed_here {
            let changed = device.change(&account_id, PASSWORD, change).await;
            assert_eq!(changed.unwrap(), CHANGED);
        } else {
            let (other, other_account) = before.sign_in(&server).await.unwrap();
            let changed = other.change(&other_account, PASSWORD, change).await;
            assert_eq!(changed.unwrap(), CHANGED);
            device.lock(&account_id).await;
            let unlocked = device.quick_unlock(&account_id, &after.password).await;
            unlocked.unwrap();
        }

        let operations = device
            .runtime
            .require_snapshot(&account_id)
            .unwrap()
            .operations
            .clone();
        assert_eq!(operations.len(), 2);
        assert!(operations.values().any(|operation| **operation == edit));
        let new = device.waiting_vault(&account_id);
        assert_eq!(new.target, old.target);
        assert_eq!(new.accepted_as, Some(old.operation_id));
        decrypt_vault_key_with_muk(
            &sent_key(&new),
            &after.master_unlock_key(&server),
            &VaultKeyWrapContext::new(new.vault_id(), &server.user().id, 1),
        )
        .expect("the waiting Vault opens with the new credentials");
    }
}

#[tokio::test]
async fn another_device_opens_with_the_new_master_password() {
    let (server, device, account_id, _, person) = open_account().await;
    let (other, other_account) = person.sign_in(&server).await.unwrap();
    let (change, _) = device.replacing_changes(&account_id, &person, 0).await;
    device.change(&account_id, PASSWORD, change).await.unwrap();

    let error = other.runtime.fetch_here(&other_account).await.unwrap_err();
    assert_eq!(error.code, RuntimeErrorCode::AuthenticationRequired);
    other.lock(&other_account).await;
    let rejected = other.quick_unlock(&other_account, PASSWORD).await;
    assert_eq!(
        rejected.unwrap_err().code,
        RuntimeErrorCode::CredentialsRejected
    );
    // Without a connection this Device only knows the old one.
    server.set_offline(true);
    let unknown = other.quick_unlock(&other_account, NEW_PASSWORD).await;
    assert_eq!(
        unknown.unwrap_err().code,
        RuntimeErrorCode::CredentialsRejected
    );
    server.set_offline(false);
    other
        .quick_unlock(&other_account, NEW_PASSWORD)
        .await
        .unwrap();
    assert_eq!(items(&other.runtime, &other_account).len(), 1);
}

/// One keyboard writes an "ü" as one character and another one as two.
#[tokio::test]
async fn both_spellings_of_a_master_password_open_the_same_account() {
    const FIRST: [&str; 2] = [
        "Gr\u{fc}\u{df}e aus K\u{f6}ln",
        "Gru\u{308}\u{df}e aus Ko\u{308}ln",
    ];
    const SECOND: [&str; 2] = ["\u{c5}ngstr\u{f6}m ", "\u{212b}ngstro\u{308}m "];
    const THIRD: [&str; 2] = ["Stra\u{df}enb\u{e4}ume", "Stra\u{df}enba\u{308}ume"];
    for (here, there) in [(0, 1), (1, 0)] {
        let server = SetupServer::new();
        let device = Device::new(&server).await;
        let kit = device.prepare().await;
        let mut request = signup();
        if let RuntimeRequest::CompleteSignup {
            master_password, ..
        } = &mut request
        {
            *master_password = FIRST[here].into();
        }
        device.request(request).await.unwrap();

        // Another Device signs in, locks and opens again, also without a connection.
        let mut person = Person::new(&kit);
        person.password = FIRST[there].into();
        let (other, account_id) = person.sign_in(&server).await.unwrap();
        for (is_offline, password) in [(true, FIRST[here]), (false, FIRST[there])] {
            server.set_offline(is_offline);
            other.lock(&account_id).await;
            other.quick_unlock(&account_id, password).await.unwrap();
        }

        let change = CredentialChange::MasterPassword {
            new_master_password: SECOND[here].into(),
        };
        let changed = other.change(&account_id, FIRST[here], change).await;
        assert_eq!(changed.unwrap(), CHANGED);
        person.password = SECOND[there].into();
        person.sign_in(&server).await.unwrap();
        // The space at the end is part of it.
        person.password = SECOND[there].trim_end().into();
        let rejected = person.sign_in(&server).await.err().unwrap();
        assert_eq!(rejected.code, RuntimeErrorCode::CredentialsRejected);

        // The change ended the first Recovery Key, so this needs one that is stored again.
        let kind = AccountKeyKind::RecoveryKey;
        let prepared = other.request(RuntimeRequest::PrepareAccountKey {
            account_id: account_id.clone(),
            current_master_password: SECOND[there].into(),
            kind,
        });
        let RuntimeResponse::AccountKeyPrepared { key, .. } = prepared.await.unwrap() else {
            panic!("the key must be answered")
        };
        let change = CredentialChange::RecoveryKey;
        other
            .change(&account_id, SECOND[there], change)
            .await
            .unwrap();
        let recovered = Device::new(&server).await;
        recovered.verify(CODE).await;
        let new_kit = recovered
            .prepare_recovery(&Kit {
                recovery_key: key.to_string(),
                secret_key: String::new(),
            })
            .await;
        recovered
            .request(RuntimeRequest::RecoverAccount {
                new_master_password: THIRD[here].into(),
            })
            .await
            .unwrap();
        person.password = THIRD[there].into();
        person.secret_key = new_kit.secret_key;
        person.sign_in(&server).await.unwrap();
    }
}

/// The old one would sign in with it as well, so a lost request would pass for a change. One that arrives would
/// end the Recovery Key for nothing.
#[tokio::test]
async fn the_current_master_password_is_no_new_one_in_any_spelling() {
    let (server, device, account_id, _, person) = open_account().await;
    let full_width = PASSWORD.replacen('f', "\u{ff46}", 1);
    let asked = || server.state.lock().unwrap().requests.len();
    let before = asked();
    for (current, new) in [
        (PASSWORD, PASSWORD),
        (PASSWORD, &*full_width),
        (&*full_width, PASSWORD),
    ] {
        let change = CredentialChange::MasterPassword {
            new_master_password: new.into(),
        };
        let refused = device.change(&account_id, current, change).await;
        let code = refused.unwrap_err().code;
        assert_eq!(code, RuntimeErrorCode::MasterPasswordUnchanged);
        assert_eq!(asked(), before, "{current} {new}");
    }
    assert!(!server.user().encrypted_master_key.is_empty());
    let (change, _) = device.replacing_changes(&account_id, &person, 0).await;
    let changed = device.change(&account_id, &full_width, change).await;
    assert_eq!(changed.unwrap(), CHANGED);
}

/// Another tab does not hear of the change, and it holds the keys of the old credentials.
#[tokio::test]
async fn new_credentials_lock_the_other_tabs_of_a_browser() {
    for (index, changed_here) in [(0, true), (1, true), (2, true), (0, false)] {
        let (server, other_browser, other_account, _, before) = open_account().await;
        let replica = new_replica();
        let storage = MemoryPlatform::new();
        let first = Device::tab(&server, &replica, &storage).await;
        let signed_in = first.sign_in(&before.password, &before.secret_key).await;
        let RuntimeResponse::SignedIn { account_id, .. } = signed_in.unwrap() else {
            panic!("a sign-in must answer with the Account")
        };
        let second = Device::tab(&server, &replica, &storage).await;
        second.quick_unlock(&account_id, PASSWORD).await.unwrap();
        first.recheck().await;
        assert_eq!(first.access(), [AccountAccessState::Unlocked]);

        let changing = if changed_here { &first } else { &other_browser };
        let changing_account = if changed_here {
            &account_id
        } else {
            &other_account
        };
        let (change, after) = changing
            .replacing_changes(changing_account, &before, index)
            .await;
        let changed = changing.change(changing_account, PASSWORD, change).await;
        assert_eq!(changed.unwrap(), CHANGED);
        if !changed_here {
            let unlocked = first.quick_unlock(&account_id, &after.password).await;
            unlocked.unwrap();
        }

        let created = second
            .request(RuntimeRequest::CreateVault {
                account_id: account_id.clone(),
                name: "Too late".into(),
                vault_type: crate::CreateVaultType::Personal,
                icon: "lock".into(),
                short_form: None,
                color: None,
            })
            .await;
        assert!(created.is_err(), "its key would be the old one");
        second.recheck().await;
        assert_eq!(second.access(), [AccountAccessState::Locked]);
        let unlocked = second.quick_unlock(&account_id, &after.password).await;
        unlocked.unwrap();
        first.recheck().await;
        for tab in [&first, &second] {
            assert_eq!(tab.access(), [AccountAccessState::Unlocked]);
            assert_eq!(items(&tab.runtime, &account_id).len(), 1);
        }
    }
}

/// The tab that opens did not hear of the change, but what is stored already has the new keys.
#[tokio::test]
async fn opening_a_tab_after_a_change_leaves_the_open_one_alone() {
    let (server, _, _, _, before) = open_account().await;
    let replica = new_replica();
    let storage = MemoryPlatform::new();
    let first = Device::tab(&server, &replica, &storage).await;
    let signed_in = first.sign_in(&before.password, &before.secret_key).await;
    let RuntimeResponse::SignedIn { account_id, .. } = signed_in.unwrap() else {
        panic!("a sign-in must answer with the Account")
    };
    let second = Device::tab(&server, &replica, &storage).await;
    let (change, after) = first.replacing_changes(&account_id, &before, 0).await;
    let changed = first.change(&account_id, PASSWORD, change).await;
    assert_eq!(changed.unwrap(), CHANGED);

    let unlocked = second.quick_unlock(&account_id, &after.password).await;
    unlocked.unwrap();
    first.recheck().await;
    for tab in [&first, &second] {
        assert_eq!(tab.access(), [AccountAccessState::Unlocked]);
        assert_eq!(items(&tab.runtime, &account_id).len(), 1);
    }
}

/// The Server answers the change, and the connection is bad afterwards. The sign-in itself brings the
/// Vault keys as they are wrapped now, so nothing here waits for a refresh.
#[tokio::test]
async fn new_credentials_open_every_tab_before_a_refresh() {
    let (server, _, _, _, before) = open_account().await;
    let replica = new_replica();
    let storage = MemoryPlatform::new();
    let first = Device::tab(&server, &replica, &storage).await;
    let signed_in = first.sign_in(&before.password, &before.secret_key).await;
    let RuntimeResponse::SignedIn { account_id, .. } = signed_in.unwrap() else {
        panic!("a sign-in must answer with the Account")
    };
    let second = Device::tab(&server, &replica, &storage).await;
    second.quick_unlock(&account_id, PASSWORD).await.unwrap();

    server.state.lock().unwrap().no_refresh = true;
    let (change, after) = first.replacing_changes(&account_id, &before, 0).await;
    let changed = first.change(&account_id, PASSWORD, change).await;
    assert_eq!(changed.unwrap(), CHANGED);
    second.recheck().await;
    assert_eq!(second.access(), [AccountAccessState::Locked]);
    let unlocked = second.quick_unlock(&account_id, &after.password).await;
    unlocked.unwrap();
    first.recheck().await;

    for tab in [&first, &second] {
        assert_eq!(tab.access(), [AccountAccessState::Unlocked]);
        assert_eq!(items(&tab.runtime, &account_id).len(), 1);
    }
}

/// The other tab reports what it does all the time, and each message makes this one look.
#[tokio::test]
async fn a_tab_that_looks_around_during_its_own_change_stays_open() {
    let (server, _, _, _, before) = open_account().await;
    let replica = new_replica();
    let storage = MemoryPlatform::new();
    let tab = Device::tab(&server, &replica, &storage).await;
    let signed_in = tab.sign_in(&before.password, &before.secret_key).await;
    let RuntimeResponse::SignedIn { account_id, .. } = signed_in.unwrap() else {
        panic!("a sign-in must answer with the Account")
    };

    let (change, _) = tab.replacing_changes(&account_id, &before, 0).await;
    replica.answers_commits_late.store(true, Ordering::SeqCst);
    let is_changed = AtomicBool::new(false);
    let changing = async {
        let changed = tab.change(&account_id, PASSWORD, change).await;
        is_changed.store(true, Ordering::SeqCst);
        changed
    };
    let looking = async {
        while !is_changed.load(Ordering::SeqCst) {
            tab.recheck().await;
            tokio::task::yield_now().await;
        }
    };
    let (changed, ()) = tokio::join!(changing, looking);

    assert_eq!(changed.unwrap(), CHANGED);
    assert_eq!(tab.access(), [AccountAccessState::Unlocked]);
    let created = tab
        .request(RuntimeRequest::CreateVault {
            account_id: account_id.clone(),
            name: "Afterwards".into(),
            vault_type: crate::CreateVaultType::Personal,
            icon: "lock".into(),
            short_form: None,
            color: None,
        })
        .await;
    assert!(created.is_ok(), "{created:?}");
    assert_eq!(items(&tab.runtime, &account_id).len(), 1);
}

#[tokio::test]
async fn no_secret_of_a_change_leaves_core_except_the_new_key() {
    let (server, device, account_id, kit, person) = open_account().await;
    let secret_key = device.new_key(&account_id, AccountKeyKind::SecretKey).await;
    let changed = device
        .change(&account_id, PASSWORD, CredentialChange::SecretKey)
        .await
        .unwrap();
    let recovery_key = device
        .new_key(&account_id, AccountKeyKind::RecoveryKey)
        .await;
    server.next_submission(Fate::AppliedThenOffline);
    let unknown = device
        .change(&account_id, PASSWORD, CredentialChange::RecoveryKey)
        .await
        .unwrap_err();
    server.set_offline(false);
    let request = RuntimeRequest::ChangeCredentials {
        account_id: account_id.clone(),
        current_master_password: PASSWORD.into(),
        change: CredentialChange::MasterPassword {
            new_master_password: NEW_PASSWORD.into(),
        },
    };
    let prepared = RuntimeResponse::AccountKeyPrepared {
        key: secret_key.as_str().into(),
        kit: crate::EmergencyKit {
            server_url: "https://vault.example.com".into(),
            email: EMAIL.into(),
            secret_key: Some(secret_key.as_str().into()),
            recovery_key: None,
        },
    };
    let visible = format!(
        "{} {} {request:?} {prepared:?} {changed:?} {unknown:?} {unknown}",
        server.all_sent(),
        serde_json::to_string(&runtime_status(&device.runtime)).unwrap(),
    );
    device.request(request).await.unwrap();

    let stored: Vec<_> = device
        .platform
        .values
        .lock()
        .unwrap()
        .iter()
        .map(|((_, key), value)| (key.clone(), value.clone()))
        .collect();
    let changed_person = Person {
        password: NEW_PASSWORD.into(),
        secret_key: secret_key.clone(),
        ..person
    };
    let master_unlock_key = BASE64.encode(changed_person.master_unlock_key(&server));
    for secret in [
        &*kit.secret_key,
        &*recovery_key,
        &*master_unlock_key,
        PASSWORD,
        NEW_PASSWORD,
        "PRIVATE KEY",
        "encryptedMasterUnlockKey",
    ] {
        assert!(!visible.contains(secret));
        assert!(stored.iter().all(|(_, value)| !value.contains(secret)));
    }
    assert!(!visible.contains(&secret_key));
    for (key, value) in &stored {
        assert_eq!(value.contains(&secret_key), key.ends_with(":quick-unlock"));
    }
}

#[tokio::test]
async fn lock_drops_a_prepared_key() {
    let (server, device, account_id, _, _) = open_account().await;
    device.new_key(&account_id, AccountKeyKind::SecretKey).await;
    device.lock(&account_id).await;
    assert!(!device.runtime.holds_account_setup());
    let change = || device.change(&account_id, PASSWORD, CredentialChange::SecretKey);
    let locked = change().await.unwrap_err();
    assert_eq!(locked.code, RuntimeErrorCode::AuthenticationRequired);
    device.quick_unlock(&account_id, PASSWORD).await.unwrap();
    let missing = change().await.unwrap_err();
    assert_eq!(missing.code, RuntimeErrorCode::AuthorityMissing);
    assert_eq!(server.submissions(), 0);
}

#[tokio::test]
async fn a_credential_change_invalidates_browser_choices_without_signing_out() {
    let (_, device, id, _, before) = open_account().await;
    let core = &device.runtime;
    let approved = core
        .approve_browser(
            std::slice::from_ref(&id),
            crate::PersonProof::MasterPassword(PASSWORD.into()),
        )
        .await
        .unwrap();
    let profile = core.connect_browser(approved).await.unwrap();
    let access = core.browser_access(&profile).await.unwrap();
    let epoch = runtime_status(core).accounts[0].unlock_epoch;
    let (change, _) = device.replacing_changes(&id, &before, 0).await;
    assert_eq!(device.change(&id, PASSWORD, change).await.unwrap(), CHANGED);
    let now = runtime_status(core);
    assert_eq!(now.accounts[0].access, AccountAccessState::Unlocked);
    assert_ne!(now.accounts[0].unlock_epoch, epoch);
    assert!(!core.browser_still_open(&access, &id));
    let current = core.browser_access(&profile).await.unwrap();
    assert!(core.browser_still_open(&current, &id));
}

/// Somebody who lost access to a Vault knows its old key, and the person has wrapped that one themselves. New
/// credentials must not make it theirs once more.
#[tokio::test]
async fn a_replaced_vault_key_does_not_get_past_new_credentials() {
    for index in 0..3 {
        let (server, device, account_id, _, before) = open_account().await;
        let user_id = server.user().id;
        let current = server.user().vault_keys[1].1.clone();
        let known = device.runtime.replica.update(&account_id, |state| {
            state.remember_own_key(ROTATED_VAULT, 4, &current);
            Ok(())
        });
        known.await.unwrap();
        let replaced = encrypt_vault_key_with_muk(
            &generate_encryption_key(),
            &before.master_unlock_key(&server),
            &VaultKeyWrapContext::new(ROTATED_VAULT, &user_id, 3),
        );
        {
            let mut state = server.state.lock().unwrap();
            let user = state.users.values_mut().next().unwrap();
            user.vault_keys[1] = (ROTATED_VAULT.into(), replaced.unwrap(), 3);
        }
        let (change, _) = device.replacing_changes(&account_id, &before, index).await;

        let refused = device.change(&account_id, PASSWORD, change).await;

        let refused = refused.unwrap_err().code;
        assert_eq!(refused, RuntimeErrorCode::VaultKeyUnconfirmed);
        assert_eq!(server.submissions(), 0);
        before.master_unlock_key(&server);
    }
}
