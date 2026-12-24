//! Shared Replica readiness for tests that exercise local writes.
//!
//! A create needs the state a real Sign-in plus Bootstrap leaves behind: a live master unlock key,
//! a ready Replica, and one personal Vault whose key that MUK opens. These fixtures build exactly
//! that, with the real wrapped-key format, so no test invents a second crypto shape.

use crate::replica::{AuthorityVaultRecord, AuthorityVaultRole, AuthorityVaultType};
#[cfg(any(test, feature = "binding-test-harness"))]
use crate::{
    http_transport::{HttpHeader, HttpMethod},
    replica::{ImmutableHttpRequest, OperationKind, OperationRecord},
};
use bittery_crypto_core::{encrypt_vault_key_with_muk, VaultKeyWrapContext};

pub(crate) const TEST_MASTER_UNLOCK_KEY: [u8; 32] = [7u8; 32];
pub(crate) const TEST_VAULT_KEY: [u8; 32] = [11u8; 32];
pub(crate) const TEST_VAULT_ID: &str = "vault-1";

/// An RSA identity shared by the whole test process. Generating 4096-bit keys takes seconds, and no
/// test that only needs a recipient cares which one it gets.
pub(crate) fn rsa_identity() -> &'static bittery_crypto_core::RsaKeyPair {
    static KEY: std::sync::OnceLock<bittery_crypto_core::RsaKeyPair> = std::sync::OnceLock::new();
    KEY.get_or_init(|| bittery_crypto_core::generate_rsa_key_pair().unwrap())
}

/// The private key of `rsa_identity`, as an Account keeps it.
pub(crate) fn encrypted_private_key() -> &'static str {
    static KEY: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    KEY.get_or_init(|| {
        let encrypted =
            bittery_crypto_core::encrypt(&rsa_identity().private_key, &TEST_MASTER_UNLOCK_KEY)
                .unwrap();
        serde_json::to_string(&encrypted).unwrap()
    })
}

/// A second identity, for tests that tell two people apart.
#[cfg(test)]
pub(crate) fn other_rsa_identity() -> &'static bittery_crypto_core::RsaKeyPair {
    static KEY: std::sync::OnceLock<bittery_crypto_core::RsaKeyPair> = std::sync::OnceLock::new();
    KEY.get_or_init(|| bittery_crypto_core::generate_rsa_key_pair().unwrap())
}

pub(crate) fn personal_vault(vault_id: &str, user_id: &str) -> AuthorityVaultRecord {
    let encrypted_vault_key = encrypt_vault_key_with_muk(
        &TEST_VAULT_KEY,
        &TEST_MASTER_UNLOCK_KEY,
        &VaultKeyWrapContext::new(vault_id, user_id, 1),
    )
    .expect("test Vault key wraps");
    AuthorityVaultRecord {
        id: vault_id.to_owned(),
        name: "Personal".to_owned(),
        vault_type: AuthorityVaultType::Personal,
        icon: None,
        image_url: None,
        encrypted_vault_key,
        role: AuthorityVaultRole::Owner,
        key_version: 1,
        key_rotation_due: false,
    }
}

/// One accepted Item, for tests that are not about its content.
#[cfg(any(test, feature = "binding-test-harness"))]
pub(crate) fn test_operation(operation_id: &str, item_id: &str) -> OperationRecord {
    OperationRecord {
        operation_id: operation_id.to_owned(),
        accepted_as: None,
        stands_for: Vec::new(),
        accepted_at: "2026-08-23T00:00:00Z".to_owned(),
        kind: OperationKind::CreateItem,
        target: crate::replica::ResourceRef::Item {
            item_id: item_id.to_owned(),
            vault_id: TEST_VAULT_ID.to_owned(),
        },
        request: ImmutableHttpRequest {
            method: HttpMethod::Put,
            path: format!("/api/v1/vaults/{TEST_VAULT_ID}/items/{item_id}"),
            headers: vec![HttpHeader {
                name: "Content-Type".to_owned(),
                value: "application/json".to_owned(),
            }],
            body: format!(r#"{{"itemId":"{item_id}"}}"#).into_bytes(),
        },
        overlay: Some(crate::replica::ItemOverlay {
            category: crate::replica::AuthorityItemCategory::Login,
            encrypted_data: format!("sealed-{item_id}"),
            encryption_iv: "AAAAAAAAAAAAAAAA".to_owned(),
            encryption_algorithm: "AES-GCM-AAD-V1".to_owned(),
            encryption_version: 1,
            encrypted_by_user_id: "user-1".to_owned(),
            favorite: false,
            version: 1,
            created_at: "2026-08-23T00:00:00Z".to_owned(),
            updated_at: "2026-08-23T00:00:00Z".to_owned(),
            deleted_at: None,
            attachments: Vec::new(),
            permanently_deleted: false,
        }),
        sealed_under: None,
        superseded: false,
        applied: false,
        rejected: None,
        position: 0,
    }
}

/// The result of a future that never waits, like everything that only uses the memory store.
#[cfg(test)]
pub(crate) fn now<T>(future: impl std::future::Future<Output = T>) -> T {
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    match std::pin::pin!(future).poll(&mut context) {
        std::task::Poll::Ready(value) => value,
        std::task::Poll::Pending => panic!("this future waits for something"),
    }
}

/// Gives an installed Account these Vaults and Items, as if a first Sync had just brought them.
#[cfg(test)]
pub(crate) async fn seed_cache(
    replica: &crate::replica::Replica,
    account_id: &crate::AccountId,
    vaults: Vec<AuthorityVaultRecord>,
    items: Vec<crate::replica::AuthorityItemRecord>,
) {
    replica
        .update(account_id, |state| {
            let cursor = crate::replica::SyncCursor::CapturedEmpty;
            state.replace_cache(vaults.clone(), items.clone(), cursor);
            Ok(())
        })
        .await
        .unwrap();
}

/// The rows of one kind, in the order of their ids.
#[cfg(test)]
pub(crate) fn rows<T: Clone>(
    rows: &std::collections::BTreeMap<String, std::sync::Arc<T>>,
) -> Vec<T> {
    rows.values().map(|row| T::clone(row)).collect()
}

/// Vaults as the Server lists them, without what only this Device knows about them.
#[cfg(test)]
pub(crate) fn as_sent<'a>(
    vaults: impl IntoIterator<Item = &'a AuthorityVaultRecord>,
) -> serde_json::Value {
    let sent = |vault| {
        let mut sent = serde_json::to_value(vault).unwrap();
        sent.as_object_mut().unwrap().remove("confirmedFrom");
        sent["members"] = serde_json::json!([]);
        sent["formerMembers"] = serde_json::json!([]);
        sent
    };
    vaults.into_iter().map(sent).collect()
}

/// An Item as the Server lists it.
#[cfg(test)]
pub(crate) fn item_as_sent(item: &crate::replica::AuthorityItemRecord) -> serde_json::Value {
    let mut sent = serde_json::to_value(item).unwrap();
    sent["inVaultSince"] = sent["createdAt"].clone();
    sent
}
