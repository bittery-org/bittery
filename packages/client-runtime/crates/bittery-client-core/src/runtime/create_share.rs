//! Creating a share link: an online command that returns the link at once.
//!
//! Only this answer carries the key. The Server gets the hash of the token and ciphertext, and
//! nothing is stored on this Device. When every answer is lost, the list of links may show one that
//! nobody can open; the person revokes it and creates another.
use super::attachment::item_and_vault;
use super::create::{item_plaintext, require_storable_item, ZeroizingJsonValue};
use super::foreground_server::{
    AttemptFuture, ForegroundServerErrors, ForegroundServerFlow, ServerCommandAttempt,
};
use super::item_content::{decode_item_plaintext, decrypt_item, SealedItem};
use super::vault_key::VaultKeyMaterial;
use super::*;
use crate::{
    protocol::{CreatedShareLink, ShareRefusal},
    replica::{AuthorityItemCategory, AuthorityItemRecord, AuthorityVaultRole},
    server_contract::{
        CreateShareOperationRejectionCode, CreateShareOperationResult, ItemCategory,
    },
    CreateShareDraft, ShareAccessMode,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use bittery_crypto_core::{decrypt, encrypt, generate_encryption_key, EncryptedData};
use serde::Serialize;
use sha2::Digest;

const ERRORS: ForegroundServerErrors = ForegroundServerErrors {
    authentication_required,
    unreachable: RuntimeErrorCode::ConnectionRequired,
};

/// The first one, and two more when no answer comes.
const ATTEMPTS: usize = 3;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CreateShareBody {
    token_hash: String,
    access_mode: crate::ShareAccessMode,
    expires_in: crate::ShareExpiration,
    is_one_time_use: bool,
    allowed_emails: Option<Vec<String>>,
    encrypted_item_data: String,
    encryption_iv: String,
    show_sender_name: bool,
}

/// One request. A repeat after a renewed Session has the same Operation ID and bytes, so the
/// Server creates one link.
struct CreateShareCommand<'a> {
    item_id: &'a str,
    operation_id: String,
    body: Vec<u8>,
}

impl ServerCommandAttempt for CreateShareCommand<'_> {
    type Output = CreateShareOperationResult;
    fn attempt<'s>(
        &'s self,
        http: &'s AuthHttpClient<'s>,
        token: &'s str,
        cancellation: RequestCancellation,
    ) -> AttemptFuture<'s, Self::Output> {
        Box::pin(http.create_share_link(
            token,
            self.item_id,
            &self.operation_id,
            &self.body,
            cancellation,
        ))
    }
}

impl Runtime {
    pub(super) async fn create_share_link(
        &self,
        account_id: AccountId,
        item_id: String,
        draft: CreateShareDraft,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        validate_share_draft(&draft)?;
        let of_the_item = |change: &OperationRecord| change.changes_item(&item_id);
        let flow =
            ForegroundServerFlow::open_after(self, &account_id, of_the_item, &cancellation, ERRORS)
                .await?;
        let is_empty = !draft.include_one_time_secret
            && flow.expected.item(&item_id).is_some_and(is_only_a_secret);
        if is_empty {
            let reason = ShareRefusal::NothingToShare;
            return Ok(RuntimeResponse::ShareLinkRefused { reason });
        }
        let (command, link_key) = seal_share(&flow.expected, &flow.session.keys, &item_id, draft)?;
        let answer = send_until_answered(&flow, &command)
            .await?
            .ok_or_else(|| invalid("the share link answer is empty"))?;
        let response = match answer {
            CreateShareOperationResult::Applied {
                base_share_url,
                expires_at,
                share_link_id,
            } => RuntimeResponse::ShareLinkCreated {
                account_id,
                item_id: item_id.clone(),
                link: CreatedShareLink {
                    share_link_id,
                    share_url: format!("{base_share_url}{}", *link_key),
                    expires_at,
                },
            },
            CreateShareOperationResult::Rejected { code } => RuntimeResponse::ShareLinkRefused {
                reason: match code {
                    CreateShareOperationRejectionCode::ItemNotFound => ShareRefusal::ItemMissing,
                    CreateShareOperationRejectionCode::VaultReadOnly => ShareRefusal::ReadOnly,
                },
            },
        };
        Ok(response)
    }
}

/// The Server decides about one Operation ID once, so the same request again makes no second link.
async fn send_until_answered(
    flow: &ForegroundServerFlow<'_>,
    command: &CreateShareCommand<'_>,
) -> Result<Option<CreateShareOperationResult>, RuntimeError> {
    for _ in 0..ATTEMPTS {
        match flow.send(command).await {
            Err(error)
                if matches!(
                    error.code,
                    RuntimeErrorCode::ConnectionRequired | RuntimeErrorCode::RetryableTransport
                ) => {}
            answer => return answer,
        }
    }
    Err(RuntimeError::new(
        RuntimeErrorCode::OutcomeUnknown,
        "nobody knows whether there is a share link now",
    ))
}

fn is_only_a_secret(item: &AuthorityItemRecord) -> bool {
    item.category == AuthorityItemCategory::Totp
}

/// The request, and the end of the link: the token and the share key.
fn seal_share<'a>(
    state: &AccountState,
    keys: &VaultKeyMaterial,
    item_id: &'a str,
    draft: CreateShareDraft,
) -> Result<(CreateShareCommand<'a>, Zeroizing<String>), RuntimeError> {
    let (item, vault) = item_and_vault(state, item_id)?;
    state.require_vault_accepting_work(&vault.id)?;
    if vault.role == AuthorityVaultRole::ReadOnly {
        return Err(RuntimeError::new(
            RuntimeErrorCode::ReadOnly,
            "the Vault of the Item is read only",
        ));
    }
    let item_draft = decrypt_item(
        keys,
        &state.user_id,
        &vault,
        &SealedItem::from_authority(&item),
        &item.category,
    )?;
    let payload = ZeroizingJsonValue::new(
        serde_json::from_str(&Zeroizing::new(
            item_plaintext(&item_draft).map_err(|_| invalid("the Item is invalid"))?,
        ))
        .map_err(|_| invalid("the Item is invalid"))?,
    );
    let mut content = build_shared_payload(payload.as_value(), &item.category)?;
    if !draft.include_one_time_secret {
        remove_one_time_secret(&mut content);
    }
    let payload = ZeroizingJsonValue::new(content);
    let payload = Zeroizing::new(
        serde_json::to_string(payload.as_value()).map_err(|_| invalid("the Item is invalid"))?,
    );

    let token = Zeroizing::new(generate_share_token());
    let share_key = Zeroizing::new(generate_encryption_key());
    let share_key_base64 = Zeroizing::new(BASE64.encode(share_key.as_slice()));
    let seal = |plaintext: &str| {
        encrypt(plaintext, share_key.as_slice())
            .map_err(|_| invalid("the shared Item could not be encrypted"))
    };
    let encrypted_item = seal(&payload)?;
    require_storable_item(&encrypted_item.ciphertext)?;
    let body = serde_json::to_vec(&CreateShareBody {
        token_hash: hex::encode(sha2::Sha256::digest(token.as_bytes())),
        access_mode: draft.access_mode,
        expires_in: draft.expires_in,
        is_one_time_use: draft.is_one_time_use,
        allowed_emails: match draft.access_mode {
            ShareAccessMode::Anyone => None,
            ShareAccessMode::EmailRestricted => Some(draft.allowed_emails),
        },
        encrypted_item_data: encrypted_item.ciphertext,
        encryption_iv: encrypted_item.iv,
        show_sender_name: draft.show_sender_name,
    })
    .map_err(|_| invalid("the share link request is invalid"))?;
    Ok((
        CreateShareCommand {
            item_id,
            operation_id: bittery_crypto_core::generate_uuid(),
            body,
        },
        Zeroizing::new(format!("{}#{}", *token, *share_key_base64)),
    ))
}

/// Opens what `seal_share` sealed, with the key from the link. Whoever has a link needs no Account, so
/// this needs no Runtime. `None` is a wrong key, changed bytes and an unknown content alike.
pub fn open_shared_item(
    share_key: &str,
    encrypted_item_data: String,
    encryption_iv: String,
) -> Option<Zeroizing<String>> {
    let share_key = Zeroizing::new(BASE64.decode(share_key).ok()?);
    let sealed = EncryptedData {
        ciphertext: encrypted_item_data,
        iv: encryption_iv,
        algorithm: "AES-GCM-AAD-V1".into(),
    };
    let item = Zeroizing::new(decrypt(&sealed, &share_key).ok()?);
    let mut content: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(&item).ok()?;
    let category = content.remove("category");
    let content = ZeroizingJsonValue::new(content.into());
    let category: ItemCategory = serde_json::from_value(category?).ok()?;
    let plaintext = Zeroizing::new(content.as_value().to_string());
    decode_item_plaintext(&plaintext, &category.into()).ok()?;
    Some(item)
}

fn validate_share_draft(draft: &CreateShareDraft) -> Result<(), RuntimeError> {
    let valid = match draft.access_mode {
        ShareAccessMode::Anyone => draft.allowed_emails.is_empty(),
        ShareAccessMode::EmailRestricted => {
            !draft.allowed_emails.is_empty()
                && draft.allowed_emails.len() <= 100
                && draft.allowed_emails.iter().all(|email| {
                    email.len() <= 320
                        && !email.chars().any(char::is_whitespace)
                        && email.split_once('@').is_some_and(|(local, domain)| {
                            !local.is_empty()
                                && !local.contains('@')
                                && !domain.contains('@')
                                && domain.split_once('.').is_some_and(|(left, right)| {
                                    !left.is_empty() && !right.is_empty()
                                })
                        })
                })
        }
    };
    if valid {
        Ok(())
    } else {
        Err(RuntimeError::new(
            RuntimeErrorCode::InvariantViolation,
            "the share access controls are invalid",
        ))
    }
}

fn generate_share_token() -> String {
    const ALPHABET: &[u8; 62] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    const UNBIASED_LIMIT: u8 = 248;
    let mut token = String::with_capacity(32);
    while token.len() < 32 {
        let entropy = Zeroizing::new(generate_encryption_key());
        for byte in entropy
            .iter()
            .copied()
            .filter(|byte| *byte < UNBIASED_LIMIT)
        {
            token.push(ALPHABET[usize::from(byte % 62)] as char);
            if token.len() == 32 {
                break;
            }
        }
    }
    token
}

/// Not even the name it has in an app for codes stays.
fn remove_one_time_secret(content: &mut serde_json::Value) {
    let content = content.as_object_mut().into_iter();
    for content in content {
        content.retain(|field, _| !field.starts_with("totp"));
    }
}

fn build_shared_payload(
    plaintext: &serde_json::Value,
    category: &AuthorityItemCategory,
) -> Result<serde_json::Value, RuntimeError> {
    let source = plaintext.as_object().ok_or_else(|| {
        RuntimeError::new(
            RuntimeErrorCode::InvariantViolation,
            "the selected Item plaintext is not an object",
        )
    })?;
    if !source
        .get("title")
        .is_some_and(serde_json::Value::is_string)
    {
        return Err(RuntimeError::new(
            RuntimeErrorCode::InvariantViolation,
            "the selected Item plaintext has no title",
        ));
    }
    let mut shared = serde_json::Map::new();
    for field in [
        "title",
        "url",
        "urls",
        "username",
        "password",
        "notes",
        "note",
        "customFields",
        "cardholderName",
        "cardNumber",
        "cvv",
        "pin",
        "expiryDate",
        "billingAddress",
        "firstName",
        "middleName",
        "lastName",
        "email",
        "addresses",
        "phoneNumbers",
        "ssn",
        "passportNumber",
        "driversLicense",
        "identityCardNumber",
        "dateOfBirth",
        "totpSecret",
        "totpIssuer",
        "totpAccountName",
        "totpAlgorithm",
        "totpDigits",
        "totpPeriod",
    ] {
        if let Some(value) = source.get(field) {
            shared.insert(field.into(), value.clone());
        }
    }
    let category = match category {
        AuthorityItemCategory::Login => "login",
        AuthorityItemCategory::SecureNote => "secure-note",
        AuthorityItemCategory::CreditCard => "credit-card",
        AuthorityItemCategory::Identity => "identity",
        AuthorityItemCategory::Totp => "totp",
    };
    shared.insert(
        "category".into(),
        serde_json::Value::String(category.into()),
    );
    Ok(serde_json::Value::Object(shared))
}

fn invalid(message: &str) -> RuntimeError {
    RuntimeError::new(RuntimeErrorCode::InvariantViolation, message)
}

fn authentication_required() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthenticationRequired,
        "Creating a share link requires an unlocked Account and Session",
    )
}
