//! A new Vault. It is stored first and sent like every other change.
use super::changes::require_not_cancelled;
use super::vault_key::{wrap_for_this_account, VaultKeyMaterial};
use super::*;
use crate::{
    http_transport::{HttpHeader, HttpMethod},
    replica::{ImmutableHttpRequest, OperationKind, OperationRecord, ResourceRef, SealedUnder},
    server_contract::VaultColor,
    CreateVaultType,
};
use bittery_crypto_core::{
    encrypt_vault_key_with_muk, generate_encryption_key, VaultKeyWrapContext,
};

pub(super) const VAULT_NAME_MAX_CHARS: usize = 200;
pub(super) const VAULT_ICON_MAX_CHARS: usize = 128;

/// What a person chose for a new Vault.
pub(super) struct NewVault {
    pub(super) name: String,
    pub(super) vault_type: CreateVaultType,
    pub(super) icon: String,
    pub(super) short_form: Option<String>,
    pub(super) color: Option<VaultColor>,
}

/// Two to five visible characters.
pub(super) fn is_short_form(value: &str) -> bool {
    let is_visible = |character: char| !character.is_whitespace() && !character.is_control();
    (2..=5).contains(&value.chars().count()) && value.chars().all(is_visible)
}

impl Runtime {
    pub(super) async fn accept_create_vault(
        &self,
        account_id: AccountId,
        mut vault: NewVault,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.ensure_open()?;
        require_not_cancelled(&cancellation, "caller cancelled before durable acceptance")?;
        for text in [&mut vault.name, &mut vault.icon] {
            *text = text.trim().to_owned();
        }
        vault.short_form = vault.short_form.map(|it| it.trim().to_owned());
        if !(1..=VAULT_NAME_MAX_CHARS).contains(&vault.name.chars().count()) {
            return Err(RuntimeError::invariant(
                "Vault name is outside the shared bound",
            ));
        }
        if !(1..=VAULT_ICON_MAX_CHARS).contains(&vault.icon.chars().count()) {
            return Err(RuntimeError::invariant(
                "Vault icon is outside the shared bound",
            ));
        }
        if !vault.short_form.as_deref().is_none_or(is_short_form) {
            return Err(RuntimeError::invariant(
                "a short form has two to five characters",
            ));
        }
        let work = self
            .accept_work(&account_id, &cancellation, |state, session, now| {
                let vault_id = bittery_crypto_core::generate_uuid();
                let operation = prepare_vault(
                    &state.user_id,
                    &session.keys,
                    &vault_id,
                    &vault,
                    vault.color.clone().unwrap_or(state.least_used_color()),
                    now,
                )?;
                Ok((operation, vault_id))
            })
            .await?;
        Ok(RuntimeResponse::VaultCreationAccepted {
            operation_id: work.operation_id,
            vault_id: work.value,
            replica_revision: work.replica_revision,
        })
    }
}

fn prepare_vault(
    user_id: &str,
    material: &VaultKeyMaterial,
    vault_id: &str,
    vault: &NewVault,
    color: VaultColor,
    accepted_at: &str,
) -> Result<OperationRecord, RuntimeError> {
    let vault_key = Zeroizing::new(generate_encryption_key());
    let encrypted_vault_key = encrypt_vault_key_with_muk(
        vault_key.as_slice(),
        material.master_unlock_key.as_slice(),
        &VaultKeyWrapContext::new(vault_id, user_id, 1),
    )
    .map_err(|_| RuntimeError::invariant("Vault key could not be wrapped"))?;
    // A sign-in with other credentials wraps the key again from this copy. Without it, nobody could
    // open a Vault that is sent after the password changed.
    let sealed_under = SealedUnder {
        key_version: 1,
        encrypted_vault_key: wrap_for_this_account(vault_key.as_slice(), material).ok_or_else(
            || {
                RuntimeError::new(
                    RuntimeErrorCode::AuthenticationRequired,
                    "the private key of the selected Account is not available",
                )
            },
        )?,
    };
    let body = serde_json::json!({
        "name": vault.name,
        "vaultType": match vault.vault_type {
            CreateVaultType::Personal => "personal",
            CreateVaultType::Shared => "team",
        },
        "encryptedVaultKey": encrypted_vault_key,
        "icon": vault.icon,
        "shortForm": vault.short_form,
        "color": color,
    });
    Ok(vault_operation(
        OperationKind::CreateVault,
        vault_id,
        HttpMethod::Put,
        format!("/api/v1/vaults/{vault_id}"),
        body.to_string().into_bytes(),
        Some(sealed_under),
        accepted_at,
    ))
}

pub(super) fn vault_operation(
    kind: OperationKind,
    vault_id: &str,
    method: HttpMethod,
    path: String,
    body: Vec<u8>,
    sealed_under: Option<SealedUnder>,
    accepted_at: &str,
) -> OperationRecord {
    OperationRecord {
        operation_id: bittery_crypto_core::generate_uuid(),
        accepted_as: None,
        stands_for: Vec::new(),
        accepted_at: accepted_at.to_owned(),
        kind,
        came_from: Vec::new(),
        target: ResourceRef::Vault {
            vault_id: vault_id.to_owned(),
        },
        request: ImmutableHttpRequest {
            method,
            path,
            headers: vec![HttpHeader {
                name: "Content-Type".into(),
                value: "application/json".into(),
            }],
            body,
        },
        overlay: None,
        sealed_under,
        superseded: false,
        applied: false,
        rejected: None,
        position: 0,
    }
}
