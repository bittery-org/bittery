use super::vault_key::wrap_for_this_account;
use super::*;
use crate::{
    replica::{
        create_vault_fingerprint, create_vault_request, OperationKind, OperationRecord,
        OperationSchedulingState, PlanMutation, RecomputedPlanResult, ResourceRef, SealedUnder,
    },
    CreateVaultType,
};
use bittery_crypto_core::{
    encrypt_vault_key_with_muk, generate_encryption_key, VaultKeyWrapContext,
};

impl Runtime {
    pub(super) async fn accept_create_vault(
        &self,
        account_id: AccountId,
        name: String,
        vault_type: CreateVaultType,
        icon: String,
        cancellation: RequestCancellation,
        accepted: impl FnOnce(),
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.ensure_open()?;
        if cancellation.is_cancelled() {
            return Err(cancelled_before_acceptance());
        }
        let name = name.trim().to_owned();
        let icon = icon.trim().to_owned();
        crate::replica::validate_create_vault_text_fields(&name, &icon).map_err(invalid_request)?;
        let execution_lock = self.account_execution_lock(&account_id)?;
        let _execution_guard = execution_lock.lock().await;
        self.ensure_open()?;
        if cancellation.is_cancelled() {
            return Err(cancelled_before_acceptance());
        }
        if self.account_access_retirement_is_pending(&account_id) {
            return Err(RuntimeError::new(
                RuntimeErrorCode::AuthenticationRequired,
                "Account lifecycle retirement is pending",
            ));
        }
        let snapshot = self.replica.snapshot(&account_id).ok_or_else(|| {
            RuntimeError::new(RuntimeErrorCode::AccountMissing, "account is not installed")
        })?;
        if self.travel_policy_verification_pending(&snapshot) {
            return Err(super::travel_policy::pending_policy());
        }
        if snapshot.failure.is_some() {
            return Err(RuntimeError::new(
                RuntimeErrorCode::AccountFailed,
                "the selected Account module has failed",
            ));
        }
        if self
            .account_access
            .lock()
            .expect("Account access lock poisoned")
            .get(&account_id)
            != Some(&AccountAccessState::Unlocked)
        {
            return Err(RuntimeError::new(
                RuntimeErrorCode::AuthenticationRequired,
                "the selected Account is signed out or locked",
            ));
        }
        let master_unlock_key = self
            .copy_live_vault_key_material(&account_id, &snapshot.incarnation)
            .ok_or_else(|| {
                RuntimeError::new(
                    RuntimeErrorCode::AuthenticationRequired,
                    "the selected Account has no live key authority",
                )
            })?;

        let operation_id = bittery_crypto_core::generate_uuid();
        let vault_id = bittery_crypto_core::generate_uuid();
        let vault_key = Zeroizing::new(generate_encryption_key());
        let encrypted_vault_key = encrypt_vault_key_with_muk(
            vault_key.as_slice(),
            master_unlock_key.master_unlock_key.as_slice(),
            &VaultKeyWrapContext::new(&vault_id, &snapshot.user_id, 1),
        )
        .map_err(|_| invalid_request("Vault key could not be wrapped"))?;
        // A sign-in with other credentials wraps the key again from this copy. Without it, nobody
        // could open a Vault that is sent after the password changed.
        let sealed_under = SealedUnder {
            key_version: 1,
            encrypted_vault_key: wrap_for_this_account(vault_key.as_slice(), &master_unlock_key)
                .ok_or_else(|| {
                    RuntimeError::new(
                        RuntimeErrorCode::AuthenticationRequired,
                        "the private key of the selected Account is not available",
                    )
                })?,
        };
        drop(master_unlock_key);
        drop(vault_key);

        let request =
            create_vault_request(&vault_id, &name, vault_type, &icon, &encrypted_vault_key)?;
        let operation = OperationRecord {
            operation_id: operation_id.clone(),
            kind: OperationKind::CreateVault,
            target: ResourceRef::Vault {
                vault_id: vault_id.clone(),
            },
            request_fingerprint: create_vault_fingerprint(&request.path, &request.body),
            request,
            accepted_item_category: None,
            sealed_under: Some(sealed_under),
            superseded: false,
            accepted_as: None,
            scheduling: OperationSchedulingState::default(),
        };
        let replica_revision = self.commit_vault_operation(snapshot, operation).await?;
        accepted();
        self.device_revision.fetch_add(1, Ordering::SeqCst);
        self.publish_all();
        self.wake_dispatch();
        if cancellation.is_cancelled() {
            return Err(RuntimeError::new(
                RuntimeErrorCode::Cancelled,
                "caller cancelled after durable Vault acceptance",
            ));
        }
        Ok(RuntimeResponse::VaultCreationAccepted {
            operation_id,
            vault_id,
            replica_revision,
        })
    }
    pub(super) async fn commit_vault_operation(
        &self,
        snapshot: ReplicaSnapshot,
        operation: OperationRecord,
    ) -> Result<u64, RuntimeError> {
        let account_id = snapshot.account_id.clone();
        let lock_epoch = snapshot.lock_epoch;
        let result = self
            .replica
            .execute_recomputing(GuardedCommitPlan::new(
                account_id.clone(),
                snapshot.incarnation,
                snapshot.revision,
                lock_epoch,
                vec![PlanMutation::AcceptOperation(operation)],
            ))
            .await;
        let replica_revision = match result {
            Ok(RecomputedPlanResult::Applied { snapshot }) => {
                let revision = snapshot.revision;
                self.replica.cache(snapshot);
                revision
            }
            Err(error) => return Err(error),
            Ok(RecomputedPlanResult::Missing) => {
                self.replica.remove_cached(&account_id);
                return Err(RuntimeError::new(
                    RuntimeErrorCode::AccountMissing,
                    "account was removed during Vault acceptance",
                ));
            }
            Ok(RecomputedPlanResult::Fenced { snapshot }) => {
                self.replica.cache(snapshot.clone());
                self.clear_live_master_unlock_keys_for_account(&account_id);
                self.account_access
                    .lock()
                    .expect("Account access lock poisoned")
                    .insert(account_id.clone(), AccountAccessState::Locked);
                self.account_lock_epochs
                    .lock()
                    .expect("Account lock epoch lock poisoned")
                    .insert(account_id.clone(), snapshot.lock_epoch);
                return Err(RuntimeError::new(
                    RuntimeErrorCode::AuthenticationRequired,
                    "Account access changed during Vault acceptance",
                ));
            }
        };
        Ok(replica_revision)
    }
}

fn invalid_request(message: &str) -> RuntimeError {
    RuntimeError::new(RuntimeErrorCode::InvariantViolation, message)
}

fn cancelled_before_acceptance() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::Cancelled,
        "caller cancelled before durable Vault acceptance",
    )
}
