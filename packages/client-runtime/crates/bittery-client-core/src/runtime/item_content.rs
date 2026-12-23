//! What is inside an Item: opening its ciphertext and the names of its files.
use super::vault_key::{unwrap_vault_key, VaultKeyMaterial};
use crate::{
    protocol::{AttachmentProjection, ItemDraft},
    replica::{
        AuthorityAttachmentRecord, AuthorityItemCategory, AuthorityItemRecord,
        AuthorityVaultRecord, ItemOverlay,
    },
    AccountId, RuntimeError, RuntimeErrorCode,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use bittery_crypto_core::{decrypt_with_aad, AadContext, EncryptedData};
use zeroize::{Zeroize, Zeroizing};

/// Ciphertext with everything it is bound to. The Server and accepted work both hold this.
pub(super) struct SealedItem<'a> {
    item_id: &'a str,
    vault_id: &'a str,
    encryption_version: i32,
    encrypted_by_user_id: &'a str,
    data: EncryptedData,
}

impl<'a> SealedItem<'a> {
    pub(super) fn from_authority(item: &'a AuthorityItemRecord) -> Self {
        Self {
            item_id: &item.id,
            vault_id: &item.vault_id,
            encryption_version: item.encryption_version,
            encrypted_by_user_id: &item.encrypted_by_user_id,
            data: EncryptedData {
                ciphertext: item.encrypted_data.clone(),
                iv: item.encryption_iv.clone(),
                algorithm: item.encryption_algorithm.clone(),
            },
        }
    }

    pub(super) fn from_overlay(
        item_id: &'a str,
        vault_id: &'a str,
        overlay: &'a ItemOverlay,
    ) -> Self {
        Self {
            item_id,
            vault_id,
            encryption_version: overlay.encryption_version,
            encrypted_by_user_id: &overlay.encrypted_by_user_id,
            data: EncryptedData {
                ciphertext: overlay.encrypted_data.clone(),
                iv: overlay.encryption_iv.clone(),
                algorithm: overlay.encryption_algorithm.clone(),
            },
        }
    }
}

pub(super) fn decrypt_item(
    muk: &VaultKeyMaterial,
    user_id: &str,
    vault: &AuthorityVaultRecord,
    item: &SealedItem<'_>,
    category: &AuthorityItemCategory,
) -> Result<ItemDraft, RuntimeError> {
    let vault_key =
        Zeroizing::new(unwrap_vault_key(vault, user_id, muk).map_err(|error| {
            RuntimeError::new(RuntimeErrorCode::InvariantViolation, error.message)
        })?);
    let plaintext = open_sealed_item(&vault_key, item)?;
    decode_item_plaintext(&plaintext, category)
}

pub(super) fn open_sealed_item(
    vault_key: &[u8],
    item: &SealedItem<'_>,
) -> Result<Zeroizing<String>, RuntimeError> {
    decrypt_with_aad(
        &item.data,
        vault_key,
        &AadContext {
            vault_id: item.vault_id.to_owned(),
            entity_id: item.item_id.to_owned(),
            entity_type: "item".into(),
            version: u64::try_from(item.encryption_version)
                .map_err(|_| invalid("Item encryption version is invalid"))?,
            user_id: item.encrypted_by_user_id.to_owned(),
        },
    )
    .map(Zeroizing::new)
    .map_err(|_| invalid("Item ciphertext could not be decrypted"))
}

pub(super) fn decode_item_plaintext(
    plaintext: &str,
    category: &AuthorityItemCategory,
) -> Result<ItemDraft, RuntimeError> {
    let invalid = |_| invalid("Item plaintext does not match its category");
    Ok(match category {
        AuthorityItemCategory::Login => {
            ItemDraft::Login(serde_json::from_str(plaintext).map_err(invalid)?)
        }
        AuthorityItemCategory::SecureNote => {
            ItemDraft::SecureNote(serde_json::from_str(plaintext).map_err(invalid)?)
        }
        AuthorityItemCategory::CreditCard => {
            ItemDraft::CreditCard(serde_json::from_str(plaintext).map_err(invalid)?)
        }
        AuthorityItemCategory::Identity => {
            ItemDraft::Identity(serde_json::from_str(plaintext).map_err(invalid)?)
        }
        AuthorityItemCategory::Totp => {
            ItemDraft::Authenticator(serde_json::from_str(plaintext).map_err(invalid)?)
        }
    })
}

pub(super) fn decrypt_attachment_projections(
    account_id: &AccountId,
    vault_id: &str,
    vault_key: &[u8],
    attachments: &[AuthorityAttachmentRecord],
) -> Vec<AttachmentProjection> {
    attachments
        .iter()
        .filter_map(|attachment| {
            if attachment.vault_id != vault_id || attachment.envelope_version <= 0 {
                return None;
            }
            let scope = |entity_type: &str, version: u64| AadContext {
                vault_id: attachment.vault_id.clone(),
                entity_id: attachment.id.clone(),
                entity_type: entity_type.to_owned(),
                version,
                user_id: attachment.uploaded_by.clone(),
            };
            let mut encoded_key = decrypt_with_aad(
                &EncryptedData {
                    ciphertext: attachment.encrypted_attachment_key.clone(),
                    iv: attachment.attachment_key_iv.clone(),
                    algorithm: attachment.attachment_key_algorithm.clone(),
                },
                vault_key,
                &scope("attachment_key", attachment.envelope_version as u64),
            )
            .ok()?;
            let decoded_key = BASE64.decode(encoded_key.as_bytes()).ok();
            encoded_key.zeroize();
            let attachment_key = Zeroizing::new(decoded_key?);
            if attachment_key.len() != 32 {
                return None;
            }
            let name = decrypt_with_aad(
                &EncryptedData {
                    ciphertext: attachment.encrypted_name.clone(),
                    iv: attachment.encryption_iv.clone(),
                    algorithm: attachment.encryption_algorithm.clone(),
                },
                &attachment_key,
                &scope("attachment_name", 1),
            )
            .ok()?;
            let content_type = decrypt_with_aad(
                &EncryptedData {
                    ciphertext: attachment.encrypted_content_type.clone(),
                    iv: attachment.encrypted_content_type_iv.clone(),
                    algorithm: attachment.encryption_algorithm.clone(),
                },
                &attachment_key,
                &scope("attachment_content_type", 1),
            )
            .ok()?;
            Some(AttachmentProjection {
                account_id: account_id.clone(),
                attachment_id: attachment.id.clone(),
                item_id: attachment.item_id.clone(),
                vault_id: attachment.vault_id.clone(),
                name,
                content_type,
                file_size: attachment.file_size,
                uploaded_by: attachment.uploaded_by.clone(),
                created_at: attachment.created_at.clone(),
            })
        })
        .collect()
}

fn invalid(message: &'static str) -> RuntimeError {
    RuntimeError::new(RuntimeErrorCode::InvariantViolation, message)
}

#[cfg(test)]
mod item_category_tests {
    use super::*;
    use crate::{
        runtime::create::item_plaintext,
        test_fixtures::{personal_vault, TEST_MASTER_UNLOCK_KEY, TEST_VAULT_ID, TEST_VAULT_KEY},
        AuthenticatorItemData, CreditCardItemData, IdentityItemData, LoginItemData,
        SecureNoteItemData,
    };
    use bittery_crypto_core::{encrypt_with_aad, AadContext};

    #[test]
    fn bootstrap_decrypts_every_authoritative_category_into_the_closed_projection() {
        let cases = vec![
            (
                AuthorityItemCategory::Login,
                ItemDraft::Login(LoginItemData {
                    title: "Login".into(),
                    url: None,
                    urls: vec![],
                    username: None,
                    password: None,
                    password_history: vec![],
                    passkeys: vec![],
                    notes: None,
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
            ),
            (
                AuthorityItemCategory::SecureNote,
                ItemDraft::SecureNote(SecureNoteItemData {
                    title: "Note".into(),
                    note: "Body".into(),
                    notes: None,
                    custom_fields: vec![],
                    tags: vec![],
                }),
            ),
            (
                AuthorityItemCategory::CreditCard,
                ItemDraft::CreditCard(CreditCardItemData {
                    title: "Card".into(),
                    cardholder_name: Some("Holder".into()),
                    card_number: Some("4111".into()),
                    cvv: Some("123".into()),
                    expiry_date: Some("12/30".into()),
                    billing_address: None,
                    notes: None,
                    custom_fields: vec![],
                    totp_secret: None,
                    totp_issuer: None,
                    totp_account_name: None,
                    totp_algorithm: None,
                    totp_digits: None,
                    totp_period: None,
                    tags: vec![],
                }),
            ),
            (
                AuthorityItemCategory::Identity,
                ItemDraft::Identity(IdentityItemData {
                    title: "Identity".into(),
                    first_name: None,
                    middle_name: None,
                    last_name: None,
                    email: None,
                    addresses: vec![],
                    phone_numbers: vec![],
                    ssn: None,
                    passport_number: None,
                    drivers_license: None,
                    date_of_birth: None,
                    notes: None,
                    custom_fields: vec![],
                    totp_secret: None,
                    totp_issuer: None,
                    totp_account_name: None,
                    totp_algorithm: None,
                    totp_digits: None,
                    totp_period: None,
                    tags: vec![],
                }),
            ),
            (
                AuthorityItemCategory::Totp,
                ItemDraft::Authenticator(AuthenticatorItemData {
                    title: "Authenticator".into(),
                    totp_secret: "secret".into(),
                    totp_issuer: None,
                    totp_account_name: None,
                    totp_algorithm: None,
                    totp_digits: None,
                    totp_period: None,
                    linked_item_id: Some("login-id".into()),
                    notes: None,
                    custom_fields: vec![],
                    tags: vec![],
                }),
            ),
        ];
        let vault = personal_vault(TEST_VAULT_ID, "user-1");
        for (category, expected) in cases {
            let encrypted = encrypt_with_aad(
                &item_plaintext(&expected).unwrap(),
                &TEST_VAULT_KEY,
                &AadContext {
                    vault_id: TEST_VAULT_ID.into(),
                    entity_id: "item-1".into(),
                    entity_type: "item".into(),
                    version: 1,
                    user_id: "user-1".into(),
                },
            )
            .unwrap();
            let sealed = SealedItem {
                item_id: "item-1",
                vault_id: TEST_VAULT_ID,
                encryption_version: 1,
                encrypted_by_user_id: "user-1",
                data: encrypted,
            };
            assert_eq!(
                decrypt_item(
                    &VaultKeyMaterial {
                        master_unlock_key: Zeroizing::new(TEST_MASTER_UNLOCK_KEY),
                        encrypted_private_key: None
                    },
                    "user-1",
                    &vault,
                    &sealed,
                    &category
                )
                .unwrap(),
                expected
            );
        }
    }

    #[test]
    fn bootstrap_rejects_plaintext_that_does_not_match_authoritative_category() {
        let vault = personal_vault(TEST_VAULT_ID, "user-1");
        let encrypted = encrypt_with_aad(
            r#"{"title":"Login","password":"secret"}"#,
            &TEST_VAULT_KEY,
            &AadContext {
                vault_id: TEST_VAULT_ID.into(),
                entity_id: "item-1".into(),
                entity_type: "item".into(),
                version: 1,
                user_id: "user-1".into(),
            },
        )
        .unwrap();
        let sealed = SealedItem {
            item_id: "item-1",
            vault_id: TEST_VAULT_ID,
            encryption_version: 1,
            encrypted_by_user_id: "user-1",
            data: encrypted,
        };
        assert_eq!(
            decrypt_item(
                &VaultKeyMaterial {
                    master_unlock_key: Zeroizing::new(TEST_MASTER_UNLOCK_KEY),
                    encrypted_private_key: None
                },
                "user-1",
                &vault,
                &sealed,
                &AuthorityItemCategory::SecureNote
            )
            .unwrap_err()
            .code,
            RuntimeErrorCode::InvariantViolation
        );
    }
}
