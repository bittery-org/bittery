//! Accounts without a sign-in, for browser tests of the generated bindings.
use super::*;

impl Runtime {
    /// Opens an Account with the keys of the fixtures.
    fn unlock_test_account(&self, account_id: &AccountId) -> Result<(), RuntimeError> {
        let alive = self.until_lock(account_id)?;
        let state = self.require_snapshot(account_id)?;
        let keys = vault_key::VaultKeyMaterial::new(
            Zeroizing::new(crate::test_fixtures::TEST_MASTER_UNLOCK_KEY),
            crate::test_fixtures::encrypted_private_key().to_owned(),
        );
        self.open_session(alive, &state, keys)
    }

    /// An installed and unlocked Account with one empty Vault.
    async fn install_test_account(
        &self,
        account_id: &AccountId,
        user_id: &str,
    ) -> Result<(), RuntimeError> {
        use crate::test_fixtures::{personal_vault, TEST_VAULT_ID};

        let incarnation = crate::Incarnation::from(format!("{}-incarnation", account_id.as_str()));
        self.replica
            .install(account_id.clone(), user_id.into(), incarnation, None, &[])
            .await?;
        let vault = personal_vault(TEST_VAULT_ID, user_id);
        self.replica
            .update(account_id, |state| {
                state.replace_cache(
                    vec![vault.clone()],
                    Vec::new(),
                    crate::replica::SyncCursor::CapturedValue {
                        id: "history_0".into(),
                    },
                );
                state.history = Some("history".into());
                Ok(())
            })
            .await?;
        Ok(())
    }

    /// What the browser matrix for new Vaults starts from. A restart keeps the persisted Replica, so
    /// Core goes on with what it accepted.
    #[doc(hidden)]
    pub async fn seed_create_vault_binding_test_authority(
        &self,
        server_url: String,
        second_account: bool,
    ) -> Result<(), RuntimeError> {
        use crate::platform_storage::{AccountMetadataDocument, CurrentSessionDocument};

        let accounts = [
            ("account-1", "user-1", "joined"),
            ("account-2", "user-2", "joined-second"),
        ];
        let mut installed = Vec::new();
        for (account_id, user_id, name) in &accounts[..1 + usize::from(second_account)] {
            let account_id = AccountId::from(*account_id);
            if self.replica.load(&account_id).await?.is_none() {
                self.install_test_account(&account_id, user_id).await?;
            }
            let incarnation = self.require_snapshot(&account_id)?.incarnation.clone();
            let metadata = AccountMetadataDocument::new(
                account_id.clone(),
                incarnation.clone(),
                (*user_id).into(),
                format!("{name}@example.test"),
                "Joined Create Vault".into(),
                server_url.clone(),
                None,
                None,
                "A3".into(),
                1_777_500_000_000,
                1_777_500_000_000,
                true,
                bittery_crypto_core::current_kdf_profile(),
            )?;
            let stored = self.platform_storage.store_account_metadata(&metadata);
            stored.await?;
            let session = CurrentSessionDocument::new(
                account_id.clone(),
                incarnation.clone(),
                format!("{name}-session-token"),
                Some(format!("{name}-session")),
                4_102_444_800_000,
                Some(4_102_444_800_000),
                "joined-encrypted-private-key".into(),
            )?;
            self.platform_storage
                .store_current_session(&session)
                .await?;
            self.unlock_test_account(&account_id)?;
            self.access().account(&account_id).describe(&metadata);
            installed.push(DeviceCatalogAccount {
                account_id,
                active_incarnation: Some(incarnation),
                removal_pending: false,
                pending_install: None,
            });
        }
        let _catalog = self.catalog().await;
        let catalog = DeviceCatalogDocument::new(installed)?;
        self.platform_storage.store_device_catalog(&catalog).await
    }
}
