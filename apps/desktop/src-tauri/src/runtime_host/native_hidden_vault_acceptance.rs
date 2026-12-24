//! A Vault edit accepted offline, inside the existing four-process real Server acceptance: it
//! survives the restart, and an incoming Travel policy may hide its Vault without losing it.
use super::{tests, NativeRuntime};
use bittery_client_core::{
    AccountId, CreateVaultType, ObservationRequest, OperationResolution, RequestCancellation,
    RuntimeErrorCode, RuntimeProjection, RuntimeRequest, RuntimeResponse, VaultTextPatch,
};
use rusqlite::{params, Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{io::Write, path::Path, time::Duration};
use zeroize::Zeroizing;

const WITNESS: &str = "acceptance-pending-vault-edit.json";
const TARGET: &str = "acceptance-pending-edit-vault";
const ORIGINAL_NAME: &str = "Native edit target";
const EDITED_NAME: &str = "Native edit applied";

#[derive(Serialize, Deserialize)]
struct Witness {
    operation_id: String,
    vault_id: String,
    operation: Value,
}

fn database(directory: &Path, name: &str) -> Result<Connection, String> {
    Connection::open_with_flags(directory.join(name), OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| "Cannot read pending Vault edit database".into())
}

fn save(directory: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(directory.join(name))
        .map_err(|_| "Cannot create restricted Vault witness")?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|_| "Cannot persist Vault witness".into())
}

fn load(directory: &Path) -> Result<Witness, String> {
    let bytes = Zeroizing::new(
        std::fs::read(directory.join(WITNESS)).map_err(|_| "Missing pending Vault edit witness")?,
    );
    serde_json::from_slice(&bytes).map_err(|_| "Invalid pending Vault edit witness".into())
}

fn decode(text: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|_| "Invalid physical Vault edit evidence".into())
}

fn accepted_row(directory: &Path, account: &AccountId, operation: &str) -> Result<Value, String> {
    let payload: String = database(directory, "replica.sqlite")?
        .query_row(
            "SELECT payload FROM rows WHERE account_id=?1 AND kind='operation' AND id=?2",
            params![account.as_str(), operation],
            |row| row.get(0),
        )
        .map_err(|_| "Missing Vault edit Operation")?;
    decode(&payload)
}

async fn wait_for_vault(
    native: &NativeRuntime,
    account: &AccountId,
    vault_id: &str,
    name: &str,
    operation_id: &str,
) -> Result<(), String> {
    tokio::time::timeout(Duration::from_secs(90), async {
        loop {
            let RuntimeProjection::Operations(operations) = tests::snapshot(
                native.core(),
                ObservationRequest::Operations {
                    account_id: account.clone(),
                },
            )?
            else {
                return Err("Cannot observe the Vault edit Operation".to_owned());
            };
            let items =
                tests::sample_acceptance_items(native, account, "Vault edit convergence wait")?;
            if operations.operations.iter().any(|operation| {
                operation.operation_id == operation_id
                    && operation.resolution == OperationResolution::Applied
            }) && items.is_some_and(|items| {
                items
                    .vaults
                    .iter()
                    .any(|vault| vault.vault_id == vault_id && vault.name == name)
            }) {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
    })
    .await
    .map_err(|_| "Vault edit did not converge through actual Server authority")?
}

pub(super) async fn create_target(
    native: &NativeRuntime,
    account: &AccountId,
    directory: &Path,
) -> Result<(), String> {
    let RuntimeResponse::VaultCreationAccepted {
        operation_id,
        vault_id,
        ..
    } = tests::acceptance_request(
        native.core(),
        RuntimeRequest::CreateVault {
            account_id: account.clone(),
            name: ORIGINAL_NAME.into(),
            vault_type: CreateVaultType::Personal,
            icon: "folder".into(),
            short_form: None,
            color: None,
        },
    )
    .await?
    else {
        return Err("Native edit target was not accepted".into());
    };
    wait_for_vault(native, account, &vault_id, ORIGINAL_NAME, &operation_id).await?;
    save(directory, TARGET, vault_id.as_bytes())
}

pub(super) async fn accept(
    native: &NativeRuntime,
    account: &AccountId,
    directory: &Path,
) -> Result<(), String> {
    let vault_id = std::fs::read_to_string(directory.join(TARGET))
        .map_err(|_| "Missing pending edit target")?;
    let RuntimeResponse::VaultUpdateAccepted { operation_id, .. } = tests::acceptance_request(
        native.core(),
        RuntimeRequest::UpdateVault {
            account_id: account.clone(),
            vault_id: vault_id.clone(),
            name: Some(EDITED_NAME.into()),
            icon: VaultTextPatch::Unchanged,
            short_form: VaultTextPatch::Unchanged,
            color: None,
        },
    )
    .await?
    else {
        return Err("Vault edit was not accepted offline".into());
    };
    let witness = Witness {
        operation: accepted_row(directory, account, &operation_id)?,
        operation_id,
        vault_id,
    };
    save(
        directory,
        WITNESS,
        &serde_json::to_vec(&witness).map_err(|_| "Cannot encode Vault edit witness")?,
    )
}

pub(super) fn verify_pending(account: &AccountId, directory: &Path) -> Result<(), String> {
    let witness = load(directory)?;
    let current = accepted_row(directory, account, &witness.operation_id)?;
    for field in ["operationId", "kind", "target", "request"] {
        if witness.operation.get(field) != current.get(field) {
            return Err("The accepted Vault edit changed before it was sent".into());
        }
    }
    Ok(())
}

pub(super) async fn converge(
    native: &NativeRuntime,
    account: &AccountId,
    directory: &Path,
) -> Result<(), String> {
    let witness = load(directory)?;
    wait_for_vault(
        native,
        account,
        &witness.vault_id,
        EDITED_NAME,
        &witness.operation_id,
    )
    .await?;
    eprintln!("Actual native Vault edit accepted offline kept its request through a restart and reached current Vault authority");
    Ok(())
}

/// Whether nothing of a Vault is stored except the work that waits for it.
fn is_erased(directory: &Path, account: &AccountId, vault: &str) -> Result<bool, String> {
    let db = database(directory, "replica.sqlite")?;
    let mut statement = db
        .prepare("SELECT id, payload FROM rows WHERE account_id=?1 AND kind<>'operation'")
        .map_err(|_| "Cannot inspect stored Vaults and Items")?;
    let rows = statement
        .query_map([account.as_str()], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|_| "Cannot read stored Vaults and Items")?;
    for row in rows {
        let (id, payload) = row.map_err(|_| "Cannot read a stored row")?;
        if id == vault || decode(&payload)?["vaultId"].as_str() == Some(vault) {
            return Ok(false);
        }
    }
    Ok(true)
}
fn diagnose_hidden(
    native: &NativeRuntime,
    directory: &Path,
    account: &AccountId,
    vault: &str,
    unrelated: &str,
) {
    if let Ok(RuntimeProjection::Items(items)) = tests::snapshot(
        native.core(),
        ObservationRequest::Items {
            account_id: account.clone(),
        },
    ) {
        eprintln!(
            "Hidden predicate projection: selectedVisible={}, unrelatedVisible={}",
            items.vaults.iter().any(|entry| entry.vault_id == vault),
            items.vaults.iter().any(|entry| entry.vault_id == unrelated)
        );
    }
    let erased = is_erased(directory, account, vault);
    eprintln!("Hidden predicate physical: erased={erased:?}");
}

async fn policy(
    credentials: &tests::AcceptanceCredentials,
    witness: &Witness,
    action: &str,
) -> Result<(), String> {
    let request =
        json!({"action":action, "vaultId":witness.vault_id, "operationId":witness.operation_id});
    let pending = credentials.policy_request.with_extension("pending");
    let mut options = std::fs::OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options
        .open(&pending)
        .and_then(|mut file| file.write_all(request.to_string().as_bytes()))
        .map_err(|_| "Cannot stage second-device policy request")?;
    std::fs::rename(&pending, &credentials.policy_request)
        .map_err(|_| "Cannot publish second-device policy request")?;
    tokio::time::timeout(Duration::from_secs(60), async {
        loop {
            if let Ok(bytes) = std::fs::read(&credentials.policy_acknowledgement) {
                if let Ok(ack) = serde_json::from_slice::<Value>(&bytes) {
                    if ["action", "vaultId", "operationId"]
                        .iter()
                        .all(|field| ack.get(field) == request.get(field))
                    {
                        return if ack["ok"] == true {
                            Ok(())
                        } else {
                            Err("Actual second-device Server policy request failed".to_owned())
                        };
                    }
                }
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .map_err(|_| "Second-device Server policy did not acknowledge")?
}

pub(super) async fn exercise_hidden(
    native: &NativeRuntime,
    account: &AccountId,
    directory: &Path,
    credentials: &tests::AcceptanceCredentials,
) -> Result<(), String> {
    let witness = load(directory)?;
    // Start with real unlocked authority visible before the other device hides it. The API
    // proxy currently holds mutations so the accepted edit cannot finish first.
    tokio::time::timeout(Duration::from_secs(45), async {
        loop {
            if let Some(items) = tests::sample_acceptance_items(
                native,
                account,
                "Incoming Travel pre-policy visible Vault wait",
            )? {
                if items
                    .vaults
                    .iter()
                    .any(|vault| vault.vault_id == witness.vault_id && vault.name == ORIGINAL_NAME)
                {
                    break Ok::<_, String>(());
                }
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .map_err(|_| "The edited Vault was not visible before incoming policy")??;
    verify_pending(account, directory)?;
    policy(credentials, &witness, "enable").await?;
    tokio::time::timeout(Duration::from_secs(60), async {
        loop {
            if let Some(items) = tests::sample_acceptance_items(
                native,
                account,
                "Incoming Travel selected Vault erasure wait",
            )? {
                if !items
                    .vaults
                    .iter()
                    .any(|vault| vault.vault_id == witness.vault_id)
                    && items
                        .vaults
                        .iter()
                        .any(|vault| vault.vault_id == credentials.target_vault_id)
                    && is_erased(directory, account, &witness.vault_id)?
                {
                    break Ok::<_, String>(());
                }
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .map_err(|_| {
        diagnose_hidden(
            native,
            directory,
            account,
            &witness.vault_id,
            &credentials.target_vault_id,
        );
        "Incoming hidden policy did not erase the stored Vault"
    })??;
    let refusal = native
        .core()
        .request(
            RuntimeRequest::UpdateVault {
                account_id: account.clone(),
                vault_id: witness.vault_id.clone(),
                name: Some("Forbidden hidden edit".into()),
                icon: VaultTextPatch::Unchanged,
                short_form: VaultTextPatch::Unchanged,
                color: None,
            },
            RequestCancellation::new(),
        )
        .await;
    if !matches!(refusal, Err(error) if matches!(error.code, RuntimeErrorCode::Cancelled | RuntimeErrorCode::AccessDenied | RuntimeErrorCode::AuthorityMissing))
    {
        return Err("Hidden Vault accepted a new native Update".into());
    }
    verify_pending(account, directory)?;
    tests::acceptance_network(credentials, "online").await?;
    // Unrelated accepted work finishes, and nothing brings the hidden Vault back.
    super::vault_acceptance::converge(native, account, directory).await?;
    tests::acceptance_converged_move(native, account, credentials, directory).await?;
    if !is_erased(directory, account, &witness.vault_id)? {
        return Err("Unrelated work restored hidden Vault authority".into());
    }
    policy(credentials, &witness, "disable").await?;
    eprintln!("Actual native incoming hidden Vault policy erased authority, refused a new edit and kept the accepted edit until the Vault was visible again");
    Ok(())
}
