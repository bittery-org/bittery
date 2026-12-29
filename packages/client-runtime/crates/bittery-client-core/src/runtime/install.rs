//! A sign-in with all credentials. It installs an Account, or replaces the sign-in of one that is
//! here already: a new incarnation of the same Account, which keeps its Items and its unsent changes.
//!
//! Several stores change one after the other. The catalog names the new incarnation first and last,
//! so a start after an interruption either finishes the installation or takes it back.
use super::changes::AccountScope;
use super::vault_key::VaultKeyMaterial;
use super::*;
use crate::{
    authentication_installation::{
        prepare_authenticated_installation, NewBiometricUnlock, PreparedSignIn,
    },
    platform_storage::{
        AccountMetadataDocument, CurrentSessionDocument, PendingAccountInstallIntent,
        QuickUnlockDocument,
    },
    replica::TravelPolicy,
    server_contract::EncryptedVaultKeyRequest,
    Incarnation,
};
use bittery_crypto_core::{generate_uuid, normalize_email, validate_secret_key, KdfProfile};
use sha2::{Digest, Sha256};

/// What is stored of a new sign-in.
pub(super) struct Installation {
    /// `None` until the Server has said it.
    pub(super) travel_policy: Option<TravelPolicy>,
    pub(super) metadata: AccountMetadataDocument,
    pub(super) quick_unlock: QuickUnlockDocument,
    pub(super) biometric_unlock: Option<NewBiometricUnlock>,
    pub(super) current_session: CurrentSessionDocument,
}

impl Runtime {
    // Match the same verified routes as the replacement confirmation, including
    // addresses which actually answered with the paired key after DHCP.
    fn at_server(&self, metadata: &AccountMetadataDocument, address: &str) -> bool {
        metadata.normalized_server_url == address
            || metadata.routes.iter().any(|route| route == address)
            || self
                .access()
                .accounts
                .get(&metadata.account_id)
                .is_some_and(|account| {
                    account.door == metadata.door && account.routes.contains(&address.to_owned())
                })
    }

    // A second sign-in may predate a saved or rediscovered route. Always
    // prefer the Account installed at this address. Never guess between aliases.
    async fn installed_at(
        &self,
        catalog: Option<&DeviceCatalogDocument>,
        address: &str,
        matches: impl Fn(&AccountMetadataDocument) -> bool,
    ) -> Result<Option<AccountMetadataDocument>, RuntimeError> {
        let mut candidates = Vec::new();
        for account in catalog.iter().flat_map(|catalog| &catalog.accounts) {
            let metadata = self.metadata_of(account).await?;
            if matches(&metadata) && self.at_server(&metadata, address) {
                candidates.push(metadata);
            }
        }
        if candidates
            .iter()
            .any(|m| m.normalized_server_url == address)
        {
            candidates.retain(|m| m.normalized_server_url == address);
        }
        if candidates.len() > 1 {
            return Err(RuntimeError::new(
                RuntimeErrorCode::AuthenticationUnavailable,
                "Device catalog has ambiguous authentication evidence",
            ));
        }
        Ok(candidates.pop())
    }

    pub(super) async fn sign_in(
        &self,
        request: RuntimeRequest,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let RuntimeRequest::SignIn {
            server_url,
            email,
            master_password,
            secret_key,
            insecure_transport_confirmed,
        } = request
        else {
            unreachable!("the caller passes a sign-in")
        };
        let master_password = Zeroizing::new(master_password);
        let mut secret_key = Zeroizing::new(secret_key);
        let alive = self.until_any_lock()?;
        let verified = alive.run(&cancellation, async {
            let http = self.setup_http(&server_url, insecure_transport_confirmed)?;
            if !validate_secret_key(&secret_key) {
                return Err(credentials_rejected());
            }
            let email = normalize_email(&email);
            let server_url = http.normalized_server_url();
            let pinned = self.known_kdf_profile(&server_url, &email).await?;
            let input = AuthenticationInput {
                email: &email,
                master_password: &master_password,
                secret_key: &secret_key,
                pinned_kdf_profile: pinned.as_ref(),
                session: None,
            };
            let desktop = http.paired_desktop(cancellation.clone()).await?;
            Ok((
                authenticate(&http, input, cancellation.clone()).await?,
                desktop,
            ))
        });
        let (verified, desktop) = verified.await?;
        let mut evidence = AuthenticationInstallationEvidence::new(
            std::mem::take(&mut *secret_key),
            insecure_transport_confirmed,
        );
        evidence.uses_desktop_server = desktop;
        let user_id = verified.user.id.clone();
        let account_id = self.install(alive, verified, evidence).await?;
        Ok(RuntimeResponse::SignedIn {
            account_id,
            user_id,
        })
    }

    /// Stores a verified sign-in and opens the Account. Nobody cancels this any more, so a Lock waits
    /// for it. Then the Account is installed and stays locked.
    pub(super) async fn install(
        &self,
        sign_in: SigningIn,
        verified: VerifiedAuthentication,
        mut evidence: AuthenticationInstallationEvidence,
    ) -> Result<AccountId, RuntimeError> {
        let own_keys = std::mem::take(&mut evidence.own_keys);
        let alive;
        let account_id = {
            let _catalog = self.catalog().await;
            self.ensure_open()?;
            let catalog = self.installed_accounts().await?;
            let previous = self
                .installed_before(catalog.as_ref(), &verified, &evidence)
                .await?;
            let previous_metadata = previous.as_ref().map(|(_, metadata)| metadata);
            let account_id = previous.as_ref().map(|(state, _)| state.account_id.clone());
            let account_id = account_id.unwrap_or_else(|| AccountId::from(generate_uuid()));
            let ended;
            (alive, ended) = self.sign_in_to(&sign_in, &account_id)?;
            ended.gone().await;
            let _sign_in = self.sign_in_of(&account_id).await?;

            let before = previous
                .as_ref()
                .map(|(state, _)| state.incarnation.clone());
            let biometric_unlock = match &before {
                Some(before) => {
                    let storage = &self.platform_storage;
                    storage.load_biometric_unlock(&account_id, before).await
                }
                None => Ok(None),
            };
            let prepared = prepare_authenticated_installation(
                verified,
                evidence,
                account_id.clone(),
                Incarnation::from(generate_uuid()),
                previous_metadata,
                // It stays on, for the master unlock key of this sign-in.
                matches!(biometric_unlock, Ok(Some(_))),
                &*self.clock,
            )?;
            let PreparedSignIn {
                travel_policy,
                keys_on_server,
                metadata,
                quick_unlock,
                biometric_unlock,
                current_session,
                master_unlock_key,
            } = prepared;
            let prepared = Installation {
                travel_policy: Some(travel_policy.clone()),
                metadata,
                quick_unlock,
                biometric_unlock,
                current_session,
            };
            let installed = self
                .store_installation(
                    catalog.as_ref(),
                    previous.as_ref().map(|it| &*it.0),
                    &prepared,
                    &own_keys,
                )
                .await;
            let state = self.show_installed(installed, &prepared.metadata)?;
            let keys = VaultKeyMaterial::new(
                master_unlock_key,
                prepared.current_session.encrypted_private_key.clone(),
            );
            let (scope, policy) = (AccountScope::from(&state), &travel_policy);
            let adopted = self.adopt_sign_in(&scope, &keys, &keys_on_server, policy);
            adopted.await?;
            let state = self.require_snapshot(&account_id)?;
            if self.access().has_left_since(&sign_in) {
                self.publish_all();
                return Ok(account_id);
            }
            if let Err(error) = self.open_session(alive.clone(), &state, keys) {
                self.publish_all();
                return Err(error);
            }
            account_id
        };
        let never = RequestCancellation::new();
        self.after_unlock(&alive, &account_id, &never).await?;
        Ok(account_id)
    }

    fn show_installed(
        &self,
        installed: Result<Arc<AccountState>, RuntimeError>,
        metadata: &AccountMetadataDocument,
    ) -> Result<Arc<AccountState>, RuntimeError> {
        let account_id = &metadata.account_id;
        let state = match installed {
            Ok(state) => state,
            Err(error) => {
                self.access().account(account_id).closed_as = AccountAccessState::SignedOut;
                self.publish_change();
                return Err(error);
            }
        };
        self.replica.cache(state.clone());
        let mut access = self.access();
        let account = access.account(account_id);
        account.closed_as = AccountAccessState::Locked;
        account.describe(metadata);
        account.waiting_reason = None;
        access.touch();
        drop(access);
        Ok(state)
    }

    /// The Account on this Device that the sign-in is for.
    async fn installed_before(
        &self,
        catalog: Option<&DeviceCatalogDocument>,
        verified: &VerifiedAuthentication,
        evidence: &AuthenticationInstallationEvidence,
    ) -> Result<Option<(Arc<AccountState>, AccountMetadataDocument)>, RuntimeError> {
        let address = &verified.normalized_server_url;
        let Some(metadata) = self
            .installed_at(catalog, address, |m| m.user_id == verified.user.id)
            .await?
        else {
            return Ok(None);
        };
        let state = self.require_snapshot(&metadata.account_id)?;
        if state.incarnation != metadata.incarnation || state.user_id != metadata.user_id {
            return Err(RuntimeError::invariant(
                "the list of Accounts and the stored Account disagree",
            ));
        }
        if metadata.normalized_server_url != *address {
            // A saved route could have changed hands. Require the previous
            // Account key as well as a verified login at this exact route.
            let known = evidence
                .recovered_from
                .as_ref()
                .unwrap_or(&verified.user.encrypted_private_key);
            let fingerprint = hex::encode(Sha256::digest(known));
            if verified.door.as_ref().and_then(|door| door.pin).is_none() {
                return Err(credentials_rejected());
            }
            let private = crate::account_keys::open_private_key(
                &verified.user.encrypted_private_key,
                &verified.master_unlock_key,
            )
            .map_err(|_| credentials_rejected())?;
            if state.opened_with.as_ref() != Some(&fingerprint) {
                // Recovery can reseal the private key before a lost reply.
                // Never learn an identity from the candidate Server.
                let public = bittery_crypto_core::public_key_from_private(&private)
                    .map_err(|_| credentials_rejected())?;
                let observed = self.platform_storage.load_known_keys(&metadata).await?;
                let key = bittery_crypto_core::public_key_fingerprint(&public)
                    .map_err(|_| credentials_rejected())?;
                if !metadata.routes.contains(address)
                    || observed.fingerprint_of(&metadata.user_id) != Some(&key)
                {
                    return Err(credentials_rejected());
                }
            }
            let whole = crate::server_address::whole_address(address, verified.door.as_ref());
            self.setup_address(&whole)?;
        }
        Ok(Some((state, metadata)))
    }

    async fn metadata_of(
        &self,
        account: &DeviceCatalogAccount,
    ) -> Result<AccountMetadataDocument, RuntimeError> {
        let active = account.active_incarnation.as_ref();
        let active =
            active.ok_or_else(|| RuntimeError::invariant("a listed Account has no sign-in"))?;
        let metadata = self
            .platform_storage
            .load_account_metadata(&account.account_id, active);
        let metadata = metadata.await?;
        metadata.ok_or_else(|| RuntimeError::invariant("an installed Account has no metadata"))
    }

    /// Until the Replica has the new incarnation, a failure takes everything back. Afterwards the next
    /// sign-in or start finishes the installation.
    async fn store_installation(
        &self,
        original: Option<&DeviceCatalogDocument>,
        before: Option<&AccountState>,
        prepared: &Installation,
        own_keys: &[EncryptedVaultKeyRequest],
    ) -> Result<Arc<AccountState>, RuntimeError> {
        let storage = &self.platform_storage;
        let metadata = &prepared.metadata;
        let (account_id, incarnation) = (&metadata.account_id, &metadata.incarnation);
        let catalog = match original {
            Some(catalog) => catalog.clone(),
            None => DeviceCatalogDocument::new(Vec::new())?,
        };
        let active_before = before.map(|before| before.incarnation.clone());
        let staged = catalog_with(
            &catalog,
            DeviceCatalogAccount {
                account_id: account_id.clone(),
                active_incarnation: active_before.clone(),
                removal_pending: false,
                pending_install: Some(PendingAccountInstallIntent {
                    incarnation: incarnation.clone(),
                    expected_active_incarnation: active_before,
                }),
            },
        )?;
        let installed = async {
            storage.store_device_catalog(&staged).await?;
            storage.store_account_metadata(metadata).await?;
            self.store_password_entry(&prepared.quick_unlock).await?;
            if let Some(biometric_unlock) = &prepared.biometric_unlock {
                self.keep_biometric_unlock(biometric_unlock).await?;
            }
            self.ensure_not_closed()?;
            let user_id = metadata.user_id.clone();
            let policy = prepared.travel_policy.as_ref();
            let known_before = match before {
                Some(_) => None,
                None => storage.load_known_before(metadata).await?,
            };
            if let Some(known_before) = &known_before {
                let mut people = storage.load_known_keys(metadata).await?;
                people.restore(known_before);
                storage.store_known_keys(&people).await?;
            }
            let state = self
                .replica
                .install(
                    account_id.clone(),
                    user_id,
                    incarnation.clone(),
                    policy,
                    own_keys,
                )
                .await?;
            let Some(known_before) = known_before else {
                return Ok(state);
            };
            let restored = self.replica.update(account_id, |state| {
                state.restore_known(&known_before);
                Ok(Arc::new(state.clone()))
            });
            restored.await?;
            storage.remove_known_before(metadata).await?;
            self.require_snapshot(account_id)
        };
        let state = match installed.await {
            Ok(state) => state,
            Err(error) => {
                // The answer may have been lost on the way back.
                let stored = self.replica.stored(account_id).await;
                if stored.is_ok_and(|stored| stored.as_deref() == before) {
                    let _ = match original {
                        Some(catalog) => storage.store_device_catalog(catalog).await,
                        None => storage.remove_device_catalog().await,
                    };
                    self.forget_incarnation(account_id, incarnation).await;
                }
                return Err(error);
            }
        };
        let installed = catalog_with(
            &staged,
            DeviceCatalogAccount {
                account_id: account_id.clone(),
                active_incarnation: Some(incarnation.clone()),
                removal_pending: false,
                pending_install: None,
            },
        )?;
        storage
            .store_current_session(&prepared.current_session)
            .await?;
        if let Some(before) = before {
            // As long as the catalog names both, nothing of the old sign-in can be left behind.
            self.forget_incarnation(account_id, &before.incarnation)
                .await;
        }
        storage.store_device_catalog(&installed).await?;
        // Another tab that starts meanwhile may take an unfinished sign-in back. It does that once.
        if !self.is_listed(account_id, incarnation).await? {
            storage.store_account_metadata(metadata).await?;
            self.store_password_entry(&prepared.quick_unlock).await?;
            storage.store_device_catalog(&installed).await?;
            if !self.is_listed(account_id, incarnation).await? {
                return Err(crate::replica::unreadable_local_data());
            }
        }
        Ok(state)
    }

    /// Whether the next start finds this sign-in, with everything that it needs.
    async fn is_listed(
        &self,
        account_id: &AccountId,
        incarnation: &Incarnation,
    ) -> Result<bool, RuntimeError> {
        let storage = &self.platform_storage;
        let catalog = storage.load_device_catalog().await?;
        let mut accounts = catalog.iter().flat_map(|catalog| &catalog.accounts);
        let is_named = accounts.any(|account| {
            account.account_id == *account_id
                && account.active_incarnation.as_ref() == Some(incarnation)
        });
        let metadata = storage.load_account_metadata(account_id, incarnation);
        let quick_unlock = storage.load_quick_unlock(account_id, incarnation);
        Ok(is_named && metadata.await?.is_some() && quick_unlock.await?.is_some())
    }

    pub(super) async fn forget_incarnation(&self, account_id: &AccountId, gone: &Incarnation) {
        let storage = &self.platform_storage;
        let _ = storage.remove_account_metadata(account_id, gone).await;
        let _ = storage.remove_unlock_material(account_id, gone).await;
    }

    /// How this Device derived the keys of the Account before. A Server cannot ask for less.
    async fn known_kdf_profile(
        &self,
        normalized_server_url: &str,
        normalized_email: &str,
    ) -> Result<Option<KdfProfile>, RuntimeError> {
        let _catalog = self.catalog().await;
        let catalog = self.installed_accounts().await?;
        let account = self
            .installed_at(catalog.as_ref(), normalized_server_url, |m| {
                normalize_email(&m.email) == normalized_email
            })
            .await?;
        Ok(account.map(|m| m.pinned_kdf_profile))
    }

    /// Installs an Account without authentication, for tests here and in the Desktop host.
    #[cfg(any(test, feature = "binding-test-harness"))]
    #[doc(hidden)]
    pub async fn install_or_replace_account(
        &self,
        account_id: AccountId,
        user_id: String,
        incarnation: Incarnation,
    ) -> Result<(), RuntimeError> {
        let _catalog = self.catalog().await;
        self.ensure_open()?;
        let ended = self
            .access()
            .close(&account_id, Some(AccountAccessState::SignedOut));
        ended.gone().await;
        let _storage = self.storage_of(&account_id).await?;
        let state = self
            .replica
            .install(account_id.clone(), user_id, incarnation, None, &[])
            .await?;
        self.replica.cache(state);
        self.access().account(&account_id).identity = None;
        self.publish_change();
        Ok(())
    }
}

/// The catalog with this entry in the place of the one the Account had.
fn catalog_with(
    catalog: &DeviceCatalogDocument,
    entry: DeviceCatalogAccount,
) -> Result<DeviceCatalogDocument, RuntimeError> {
    let mut accounts = catalog.accounts.clone();
    accounts.retain(|account| account.account_id != entry.account_id);
    accounts.push(entry);
    catalog.with_accounts(accounts)
}
