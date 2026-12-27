mod account_deletion;
mod account_setup;
#[cfg(feature = "mobile")]
mod answering;
#[cfg(all(test, feature = "mobile"))]
mod answering_tests;
#[cfg(feature = "mobile")]
mod app_links;
#[cfg(feature = "mobile")]
mod app_logins;
mod attachment;
mod audit_log;
#[cfg(feature = "binding-test-harness")]
mod binding_seeds;
mod biometric;
mod cards;
mod changes;
mod confirmed_keys;
mod create;
mod create_share;
mod create_vault;
mod credential_change;
mod current_user;
mod desktop_app;
mod device_notes;
mod device_sessions;
#[cfg(test)]
mod edit_and_move_tests;
mod export;
mod failure;
mod fill_steps;
mod find_server;
#[cfg(test)]
mod first_load_tests;
mod foreground_server;
mod form_drafts;
#[cfg(test)]
mod form_drafts_tests;
mod former_members;
mod freshness;
mod give_access;
mod hints;
mod import;
pub(crate) mod import_formats;
mod import_upload;
mod inactivity;
mod install;
mod invitations;
mod item_content;
mod item_form;
mod item_list;
mod item_search;
mod item_totp;
mod known_keys;
mod leaks;
mod local_access;
mod local_data;
mod lock;
mod logins;
mod made_passwords;
mod move_to_account;
mod my_invitations;
mod naming;
mod open;
mod other_tabs;
mod outcome;
mod passkeys;
mod password_here;
#[cfg(feature = "mobile")]
mod password_report;
#[cfg(feature = "mobile")]
mod phone_passkeys;
mod private_item_commands;
mod projections;
#[cfg(feature = "mobile")]
mod protects;
mod quiet_websites;
mod renewal;
mod reseal;
mod rotation;
mod sealed_notes;
mod server_logins;
mod server_routes;
pub use server_routes::DirectRoutes;
mod session;
mod share_management;
mod shown_forms;
mod shown_items;
#[cfg(feature = "mobile")]
mod suggestions;
#[cfg(all(test, feature = "mobile"))]
mod suggestions_tests;
mod sync;
mod team_admin;
mod team_page;
mod teardown;
mod totp_link;
mod travel_commands;
mod travel_policy;
mod unsaved_changes;
#[cfg(test)]
mod vault_count_tests;
mod vault_key;
mod vault_mutation;
mod versions;
#[cfg(any(test, feature = "binding-test-harness"))]
mod without_host;
mod worker;

#[cfg(test)]
mod account_page_tests;
#[cfg(test)]
mod account_setup_tests;
#[cfg(all(test, feature = "mobile"))]
mod app_logins_tests;
#[cfg(test)]
mod attachment_tests;
#[cfg(test)]
mod audit_log_tests;
#[cfg(test)]
mod biometric_tests;
#[cfg(test)]
mod confirmed_keys_tests;
#[cfg(test)]
mod create_share_tests;
#[cfg(test)]
mod create_tests;
#[cfg(test)]
mod create_vault_tests;
#[cfg(test)]
mod current_user_tests;
#[cfg(test)]
mod desktop_app_tests;
#[cfg(test)]
mod device_notes_tests;
#[cfg(test)]
mod device_sessions_tests;
#[cfg(test)]
mod fill_steps_tests;
#[cfg(test)]
mod find_server_tests;
#[cfg(test)]
mod former_members_tests;
#[cfg(test)]
mod give_access_tests;
#[cfg(test)]
mod import_tests;
#[cfg(test)]
mod invitation_tests;
#[cfg(test)]
mod item_form_tests;
#[cfg(test)]
mod item_list_tests;
#[cfg(test)]
mod item_move_tests;
#[cfg(test)]
mod item_totp_tests;
#[cfg(test)]
mod leaks_tests;
#[cfg(test)]
mod logins_tests;
#[cfg(test)]
mod made_passwords_tests;
#[cfg(test)]
mod move_to_account_tests;
#[cfg(test)]
mod my_invitation_tests;
#[cfg(test)]
pub(crate) mod operation_fixtures;
#[cfg(test)]
mod other_tabs_tests;
#[cfg(test)]
mod own_share_links_tests;
#[cfg(test)]
mod passkeys_tests;
#[cfg(test)]
mod password_here_tests;
#[cfg(all(test, feature = "mobile"))]
mod password_report_tests;
#[cfg(all(test, feature = "mobile"))]
mod phone_passkeys_tests;
#[cfg(test)]
mod reseal_tests;
#[cfg(test)]
mod restored_server_tests;
#[cfg(test)]
mod rotation_tests;
#[cfg(test)]
mod server_address_tests;
#[cfg(test)]
mod server_logins_tests;
#[cfg(test)]
mod session_tests;
#[cfg(test)]
mod share_management_tests;
#[cfg(test)]
mod share_unsent_tests;
#[cfg(test)]
mod sign_in_tests;
#[cfg(test)]
mod signed_out_tests;
#[cfg(test)]
mod startup_tests;
#[cfg(test)]
mod store_tests;
#[cfg(test)]
mod team_admin_tests;
#[cfg(test)]
mod team_page_tests;
#[cfg(test)]
mod teardown_tests;
#[cfg(test)]
mod test_files;
#[cfg(test)]
mod test_runtime;
#[cfg(test)]
mod test_server;
#[cfg(test)]
mod test_team;
#[cfg(test)]
mod travel_mode_tests;
#[cfg(test)]
mod vault_look_tests;
#[cfg(test)]
mod vault_mutation_tests;
#[cfg(test)]
mod vault_people_tests;
#[cfg(test)]
mod versions_tests;
#[cfg(test)]
mod worker_tests;

pub use attachment::{
    FileSource, FileTarget, ObjectDownload, ObjectStorage, ObjectUpload, ObjectUploadOutcome,
    RequestFile, TransferFailed,
};
pub use biometric::{BiometricPort, BiometricPromptResult};
pub use create_share::open_shared_item;
pub use desktop_app::{BrowserAccess, BrowserGrant, PersonProof};
pub use local_data::{LocalDatabases, Turn};
pub use session::ObservationHandle;

use projections::{shown_operation, spelled, visible_vaults};
use session::{Access, Alive, Locks, Session, SigningIn};

use crate::{
    auth_http::{AuthClientConfig, AuthHttpClient},
    authentication::{
        authenticate, credentials_rejected, AuthenticationInput, VerifiedAuthentication,
    },
    authentication_installation::{
        prepare_quick_unlock, seal_biometric_unlock, AuthenticationInstallationEvidence, Clock,
        SystemClock,
    },
    device_timer::{DeviceTimer, SystemDeviceTimer},
    http_transport::{HttpTransport, SerializedHttpExecutor},
    platform_storage::{
        DeviceCatalogAccount, DeviceCatalogDocument, PlatformStorage,
        SerializedPlatformStorageExecutor,
    },
    replica::{
        AccountState, OperationRecord, Replica, ReplicaPersistence, SerializedReplicaExecutor,
        SerializedReplicaPersistence,
    },
    server_address::{open_picture, picture_key, ServerAddress, TlsPin},
    AccountAccessState, AccountDisplayIdentity, AccountId, AccountWaitingReason, ItemProjection,
    ItemProjectionStatus, ObservationRequest, ObservationSink, OfflineStatus, RequestCancellation,
    RuntimeError, RuntimeErrorCode, RuntimeProjection, RuntimeRequest, RuntimeResponse,
    TeardownPhase, TeardownScope, TeardownStatus, WordLanguage,
};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex, Weak,
    },
};
use zeroize::{Zeroize, Zeroizing};

pub struct Runtime {
    replica: Arc<Replica>,
    platform_storage: Arc<PlatformStorage>,
    http_transport: Arc<HttpTransport>,
    auth_client_config: Option<AuthClientConfig>,
    /// What the host has said last.
    language: Mutex<Option<WordLanguage>>,
    access: Mutex<Access>,
    /// Held while the list of Accounts changes, and before any of `storage`.
    catalog: tokio::sync::Mutex<()>,
    storage: Locks<AccountId>,
    /// Two passwords at the same moment count as two.
    password_tries: Locks<AccountId>,
    /// Renaming a file changes the version of its Item, so the changes of one Item wait for it.
    item_changes: Locks<(AccountId, String)>,
    ready: AtomicBool,
    closed: AtomicBool,
    closing: tokio::sync::Mutex<()>,
    biometric: biometric::BiometricState,
    inactivity: inactivity::InactivityState,
    work: worker::ServerWork,
    clock: Arc<dyn Clock>,
    device_timer: Arc<dyn DeviceTimer>,
    object_storage: Mutex<Option<Arc<dyn ObjectStorage>>>,
    local_databases: Mutex<Option<Arc<dyn LocalDatabases>>>,
}

impl Runtime {
    #[doc(hidden)]
    pub fn with_configured_serialized_executors(
        replica: Arc<dyn SerializedReplicaExecutor>,
        platform: Arc<dyn SerializedPlatformStorageExecutor>,
        http: Arc<dyn SerializedHttpExecutor>,
        auth_config: AuthClientConfig,
    ) -> Arc<Self> {
        Self::with_executors(replica, platform, http, Some(auth_config))
    }

    #[cfg_attr(
        target_arch = "wasm32",
        allow(
            clippy::arc_with_non_send_sync,
            reason = "the Web executors and Runtime share one single-threaded Worker"
        )
    )]
    fn with_executors(
        replica: Arc<dyn SerializedReplicaExecutor>,
        platform: Arc<dyn SerializedPlatformStorageExecutor>,
        http: Arc<dyn SerializedHttpExecutor>,
        auth_config: Option<AuthClientConfig>,
    ) -> Arc<Self> {
        let platform_storage = PlatformStorage::for_platform(
            platform,
            auth_config
                .as_ref()
                .map_or(crate::ClientPlatform::Web, |config| config.platform),
        );
        Self::with_persistence(
            Arc::new(SerializedReplicaPersistence::new(replica)),
            Arc::new(platform_storage),
            Arc::new(HttpTransport::new(http)),
            auth_config,
            false,
            Arc::new(SystemClock),
            Arc::new(SystemDeviceTimer),
        )
    }

    #[cfg_attr(
        target_arch = "wasm32",
        allow(
            clippy::arc_with_non_send_sync,
            reason = "the Web Runtime is confined to one Worker, while Arc preserves shared binding ownership"
        )
    )]
    #[allow(
        clippy::too_many_arguments,
        reason = "one private constructor owns every Runtime port, including the Device clock and timer"
    )]
    fn with_persistence(
        persistence: Arc<dyn ReplicaPersistence>,
        platform_storage: Arc<PlatformStorage>,
        http_transport: Arc<HttpTransport>,
        auth_client_config: Option<AuthClientConfig>,
        ready: bool,
        clock: Arc<dyn Clock>,
        device_timer: Arc<dyn DeviceTimer>,
    ) -> Arc<Self> {
        Arc::new(Self {
            replica: Arc::new(Replica::new(persistence)),
            platform_storage,
            http_transport,
            auth_client_config,
            language: Mutex::default(),
            access: Mutex::default(),
            catalog: tokio::sync::Mutex::default(),
            storage: Locks::default(),
            password_tries: Locks::default(),
            item_changes: Locks::default(),
            ready: AtomicBool::new(ready),
            closed: AtomicBool::new(false),
            closing: tokio::sync::Mutex::default(),
            biometric: biometric::BiometricState::default(),
            inactivity: inactivity::InactivityState::default(),
            work: worker::ServerWork::default(),
            clock,
            device_timer,
            object_storage: Mutex::default(),
            local_databases: Mutex::default(),
        })
    }

    /// Where the content of files is kept.
    #[doc(hidden)]
    pub fn install_object_storage(&self, storage: Arc<dyn ObjectStorage>) {
        let installed = self.object_storage.lock();
        *installed.expect("object storage lock poisoned") = Some(storage);
    }

    pub async fn request(
        &self,
        request: RuntimeRequest,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.answer(request, None, cancellation, |outcome| outcome)
            .await
    }

    /// `deliver` hands the answer to the host. It runs in one step with the last look at the Session,
    /// so it must not wait or call the Runtime.
    pub async fn answer<T>(
        &self,
        request: RuntimeRequest,
        mut file: Option<RequestFile>,
        cancellation: RequestCancellation,
        deliver: impl FnOnce(Result<RuntimeResponse, RuntimeError>) -> T,
    ) -> T {
        #[cfg(test)]
        let asked = crate::protocol::answers::type_of(&request);
        // Hosts compose many requests in one task, so the largest one must not fill their frames.
        let answer = Box::pin(self.handle(request, &mut file, &cancellation)).await;
        #[cfg(test)]
        if let Ok(response) = &answer.outcome {
            crate::protocol::answers::check(&asked, response);
        }
        self.hand_over(answer, file, deliver)
    }

    /// The whole address of a Server when an Account on this Device knows its secret part, for whoever
    /// has only the first half. A secret that somebody just typed counts more.
    pub fn known_address(&self, address: &str) -> String {
        self.known_address_in(&self.access(), address)
    }

    fn known_address_in(&self, access: &session::Access, address: &str) -> String {
        let Ok(mut typed) = ServerAddress::parse(address, true) else {
            return address.to_owned();
        };
        if typed.tls_pin().is_some() {
            return address.to_owned();
        }
        let url = typed.url.as_str().trim_end_matches('/');
        let known = access
            .accounts
            .values()
            .filter_map(|account| {
                let server = &account.identity.as_ref()?.server_url;
                account.door.as_ref().filter(|_| server == url)
            })
            .max_by_key(|door| door.pin.is_some());
        // A pasted address can change the door. Omitting the pin cannot turn off a previous scan.
        match (typed.door.as_mut(), known) {
            (Some(door), Some(known)) => door.pin = known.pin,
            (None, Some(known)) => typed.door = Some(known.clone()),
            (_, None) => return address.to_owned(),
        }
        typed.whole()
    }

    /// Accounts can be paired again one at a time. While they disagree, never guess which
    /// key to use for a request without an Account. Existing Sessions keep their own keys.
    fn server_pin(
        access: &session::Access,
        url: &url::Url,
    ) -> Result<Option<TlsPin>, RuntimeError> {
        let origin = url.origin();
        let mut pins = access.accounts.values().filter_map(|account| {
            let pin = account.door.as_ref()?.pin?;
            let server = url::Url::parse(&account.identity.as_ref()?.server_url).ok()?;
            (server.origin() == origin || account.routes.contains(&origin.ascii_serialization()))
                .then_some(pin)
        });
        let first = pins.next();
        if pins.any(|pin| Some(pin) != first) {
            return Err(RuntimeError::new(
                RuntimeErrorCode::ServerKeyMismatch,
                "pair again to choose the Server key",
            ));
        }
        Ok(first)
    }

    /// Keep a picture and its trust decision together even if the Account signs out meanwhile.
    /// Hosts can only read pictures from an Account's Server through this interface.
    pub fn server_picture(&self, address: String) -> Option<(String, Option<TlsPin>)> {
        let access = self.access();
        let url = url::Url::parse(&address).ok()?;
        let pin = Self::server_pin(&access, &url).ok()?;
        let (identity, base) = access.accounts.values().find_map(|account| {
            let identity = account.identity.as_ref()?;
            let base = std::iter::once(&identity.server_url)
                .chain(&account.routes.saved)
                .find(|base| crate::server_address::is_picture(&url, base))?;
            Some((identity, base))
        })?;
        let mut picture = Some(address.replacen(base, &identity.server_url, 1));
        open_picture(
            &mut picture,
            &identity.server_url,
            identity.picture_key.as_deref(),
        );
        Some((picture?, pin))
    }

    /// What does not depend on the next Lock, and what only this Device takes part in.
    async fn handle(
        &self,
        request: RuntimeRequest,
        file: &mut Option<RequestFile>,
        cancellation: &RequestCancellation,
    ) -> Answer {
        use RuntimeRequest as Request;
        #[cfg(feature = "mobile")]
        if self.only_answers() {
            if let Err(error) = self.before_an_answer(&request).await {
                return Answer::from(Err(error));
            }
        }
        let cancelled = || cancellation.clone();
        let outcome = match request {
            Request::ConfirmServerKey { address } => {
                self.find_server(&address, false, true, cancelled()).await
            }
            Request::FindServer {
                address,
                insecure_transport_confirmed,
            } => {
                self.find_server(&address, insecure_transport_confirmed, false, cancelled())
                    .await
            }
            Request::ReadSecretKeyHint {
                server_url,
                email,
                insecure_transport_confirmed: confirmed,
            } => {
                self.read_secret_key_hint(&server_url, &email, confirmed, cancelled())
                    .await
            }
            request @ Request::SignIn { .. } => self.sign_in(request, cancelled()).await,
            request @ (Request::PrepareSignup
            | Request::CompleteSignup { .. }
            | Request::SendRecoveryCode { .. }
            | Request::VerifyRecovery { .. }
            | Request::PrepareRecovery { .. }
            | Request::RecoverAccount { .. }
            | Request::DiscardAccountSetup) => {
                self.request_account_setup(request, cancelled()).await
            }
            Request::QuickUnlock {
                account_id,
                master_password,
            } => {
                let password = Zeroizing::new(master_password);
                #[cfg(feature = "mobile")]
                if self.only_answers() {
                    let opened = self.open_to_answer(account_id, &password, cancellation);
                    return Answer::from(opened.await);
                }
                self.quick_unlock(account_id, &password, cancellation).await
            }
            Request::QuickUnlockAccounts {
                account_ids,
                master_password,
            } => {
                let password = Zeroizing::new(master_password);
                self.quick_unlock_accounts(account_ids, &password, cancellation)
                    .await
            }
            request @ (Request::BiometricAvailability { .. }
            | Request::SetBiometricEnabled { .. }
            | Request::BiometricUnlock { .. }
            | Request::BiometricUnlockAccounts { .. }
            | Request::SetMasterPasswordReentryPeriod { .. }) => {
                self.request_biometric(request, cancelled()).await
            }
            Request::Lock { account_id } => {
                let access = self.lock(&account_id).await;
                access.map(|access| RuntimeResponse::AccessChanged { account_id, access })
            }
            Request::SignOut { account_id } => {
                let access = self.sign_out(&account_id).await;
                access.map(|access| RuntimeResponse::AccessChanged { account_id, access })
            }
            Request::RemoveAccount { account_id } => self.remove_account(account_id).await,
            Request::Wipe => self.teardown(TeardownScope::Device).await,
            request @ Request::PrepareEmailChange { .. } => {
                self.prepare_email_change(request, cancelled()).await
            }
            request @ Request::ChangeCredentials { .. } => {
                self.change_credentials(request, cancelled()).await
            }
            request @ Request::DeleteAccount { .. } => {
                self.delete_account(request, cancelled()).await
            }
            Request::LeaveTeam {
                account_id,
                team_id,
            } => self.leave_team(account_id, team_id, cancellation).await,
            request @ (Request::LocalSecuritySettings { .. }
            | Request::SetInactivityTimeout { .. }
            | Request::RecordActivity { .. }) => self.request_local_security(request).await,
            Request::SuggestVaultIcon { name } => Ok(RuntimeResponse::VaultIconSuggested {
                icon: crate::vault_icon::icon_for(&name).into(),
            }),
            Request::MakePassword { recipe } => match crate::new_password::make(recipe) {
                Some(made) => Ok(RuntimeResponse::PasswordMade { made }),
                None => Err(RuntimeError::invariant("no password is made like this")),
            },
            #[cfg(feature = "mobile")]
            Request::RatePassword { password } => Ok(RuntimeResponse::PasswordRated {
                strength: crate::password_rating::rate(&password),
            }),
            Request::WriteEmergencyKit { kit } => match crate::emergency_kit::write(&kit) {
                Some(text) => Ok(RuntimeResponse::EmergencyKitWritten {
                    text: text.as_str().into(),
                }),
                None => Err(RuntimeError::invariant("this is no Emergency Kit")),
            },
            Request::ReadServerCode { text } => Ok(RuntimeResponse::ServerCodeRead {
                address: crate::server_address::read_code(&text),
            }),
            Request::ReadEmergencyKit { text } => Ok(RuntimeResponse::EmergencyKitRead {
                kit: crate::emergency_kit::read(&text),
            }),
            Request::RecheckDevice => self.recheck_device().await,
            #[cfg(feature = "mobile")]
            Request::AppLeft { awaits_answer } => self.app_left(awaits_answer).await,
            Request::NetworkReturned => self.ensure_open().map(|()| {
                self.note_network_returned();
                RuntimeResponse::NetworkReturnNoted
            }),
            Request::SetLanguage { language } => self.ensure_not_closed().map(|()| {
                *self.language.lock().expect("language lock poisoned") = Some(language);
                RuntimeResponse::LanguageSet
            }),
            Request::InspectLocalData => self.inspect_local_data().await,
            Request::ResetLocalData => self.reset_local_data().await,
            Request::AcknowledgeLostChanges { account_id } => {
                self.acknowledge_lost_changes(account_id).await
            }
            Request::SaveUnsavedChange {
                account_id,
                operation_id,
                vault_id,
            } => {
                self.save_unsaved_change(account_id, operation_id, vault_id, cancelled())
                    .await
            }
            Request::ChooseVersion {
                account_id,
                operation_id,
                keep,
                guard,
            } => {
                self.choose_version(account_id, operation_id, keep, guard, cancelled())
                    .await
            }
            Request::SaveNewerItems {
                account_id,
                vault_id,
            } => self.save_newer_items(account_id, vault_id).await,
            Request::DismissUnsavedChange {
                account_id,
                operation_id,
            } => self.dismiss_unsaved_change(account_id, operation_id).await,
            Request::ConfirmVaultKey {
                account_id,
                vault_id,
                key_id,
            } => self.confirm_vault_key(account_id, vault_id, key_id).await,
            Request::DeleteVault {
                account_id,
                vault_id,
                items,
                trashed,
            } => {
                let confirmed = (items, trashed);
                self.accept_vault_deletion(account_id, vault_id, confirmed, cancelled())
                    .await
            }
            Request::UpdateVault {
                account_id,
                vault_id,
                name,
                icon,
                short_form,
                color,
            } => {
                let change = vault_mutation::VaultChange {
                    name,
                    icon,
                    short_form,
                    color,
                };
                self.accept_vault_update(account_id, vault_id, change, cancelled())
                    .await
            }
            Request::CreateVault {
                account_id,
                name,
                vault_type,
                icon,
                short_form,
                color,
            } => {
                let vault = create_vault::NewVault {
                    name,
                    vault_type,
                    icon,
                    short_form,
                    color,
                };
                self.accept_create_vault(account_id, vault, cancelled())
                    .await
            }
            Request::CreateItem {
                account_id,
                vault_id,
                draft,
            } => {
                self.accept_create_login_item(account_id, vault_id, draft, None, cancelled())
                    .await
            }
            Request::PlanImportBatch {
                account_id,
                count,
                reservation,
            } => self.plan_import_batch(&account_id, count as usize, reservation),
            Request::ImportItems {
                reservation,
                account_id,
                vault_id,
                items,
            } => {
                self.accept_import_items(account_id, vault_id, items, reservation, cancelled())
                    .await
            }
            Request::DuplicateItem {
                account_id,
                source_item_id,
                source_guard,
                title,
            } => {
                self.accept_duplicate_item(
                    account_id,
                    source_item_id,
                    source_guard,
                    title,
                    cancelled(),
                )
                .await
            }
            Request::SetItemFavorite {
                account_id,
                item_id,
                favorite,
            } => {
                self.accept_favorite(account_id, item_id, favorite, cancelled())
                    .await
            }
            Request::NoteItemUsed {
                account_id,
                item_id,
            } => self.note_item_used(account_id, &item_id).await,
            Request::NoteVaultOpened {
                account_id,
                vault_id,
            } => self.note_vault_opened(account_id, &vault_id).await,
            Request::SetLeakCheck { account_id, is_on } => {
                self.set_leak_check(account_id, is_on).await
            }
            Request::NotePasswordHandled {
                account_id,
                item_id,
                is_handled,
            } => {
                self.note_password_handled(account_id, &item_id, is_handled)
                    .await
            }
            Request::FindLogins { address } => return self.find_logins(&address),
            Request::FindShownForms { address } => self.shown_forms(&address),
            Request::FindServerLogins {
                address,
                account_id,
            } => return self.find_server_logins(&address, account_id.as_ref()),
            Request::FillInNext {
                place,
                address,
                user_name,
                wanted,
            } => return self.fill_in_next(&place, &address, user_name.as_deref(), &wanted),
            Request::FindWhatToSave {
                typed,
                page,
                account_id,
            } => return self.find_what_to_save(&typed, &page, account_id.as_ref()),
            Request::SearchItems {
                account_id,
                query,
                vault_id,
            } => return self.search_items(&account_id, &query, vault_id.as_deref()),
            Request::CheckItemDraft {
                account_id,
                guard,
                mut draft,
            } => {
                let wrong = self.read_changed_form(&account_id, &mut draft, &guard);
                wrong.map(|wrong| {
                    wrong.map_or(RuntimeResponse::ItemDraftFits, |field| {
                        RuntimeResponse::ItemDraftRefused { field }
                    })
                })
            }
            Request::CountVaultItems {
                account_id,
                vault_id,
            } => return self.count_vault_items(&account_id, &vault_id),
            Request::CountTwins {
                account_id,
                vault_id,
                category,
                title,
            } => return self.count_twins(&account_id, &vault_id, category, &title),
            Request::CountPasswordsSeen {
                account_id,
                vault_ids,
            } => return self.count_passwords_seen(&account_id, &vault_ids),
            Request::SuggestItemValues {
                account_id,
                vault_id,
                written,
            } => return self.suggest_item_values(&account_id, &vault_id, written.as_ref()),
            Request::ReadTotpLink { link } => Ok(RuntimeResponse::TotpLinkRead {
                setup: totp_link::read(&link),
            }),
            Request::ReadItemValue {
                account_id,
                item_id,
                step,
            } => return self.read_item_value(&account_id, &item_id, step),
            #[cfg(feature = "mobile")]
            Request::FindLoginsForApp { app } => {
                return self.find_logins_for_app(app, cancellation).await
            }
            #[cfg(feature = "mobile")]
            Request::FindWhatToSaveForApp {
                app,
                user_name,
                password,
                account_id,
            } => {
                let preferred = account_id.as_ref();
                return self
                    .find_what_to_save_for_app(app, &user_name, &password, preferred, cancellation)
                    .await;
            }
            #[cfg(feature = "mobile")]
            Request::RememberLoginApp {
                account_id,
                item_id,
                app,
                name,
            } => {
                self.remember_login_app(account_id, &item_id, app, &name)
                    .await
            }
            #[cfg(feature = "mobile")]
            Request::ForgetLoginApp {
                account_id,
                item_id,
                package_name,
            } => {
                self.forget_login_app(account_id, &item_id, &package_name)
                    .await
            }
            #[cfg(feature = "mobile")]
            Request::FindPhonePasskeyPlaces { .. } if !self.is_any_open() => {
                Ok(RuntimeResponse::PasskeyChoices {
                    choices: Vec::new(),
                })
            }
            #[cfg(feature = "mobile")]
            Request::FindPhonePasskeys {
                caller,
                rp_id,
                allowed,
            } => {
                return self
                    .find_phone_passkeys(&caller, rp_id.as_deref(), &allowed, cancellation)
                    .await
            }
            #[cfg(feature = "mobile")]
            Request::FindPhonePasskeyPlaces {
                caller,
                rp_id,
                user_name,
            } => match self
                .party_for(&caller, rp_id.as_deref(), cancellation)
                .await
            {
                Ok(party) => {
                    return self.find_passkey_places(&party.origin, Some(&party.id), &user_name)
                }
                Err(error) => Err(error),
            },
            Request::FindPasskeys {
                origin,
                rp_id,
                allowed,
            } => return self.find_passkeys(&origin, rp_id.as_deref(), &allowed),
            Request::FindPasskeyPlaces {
                origin,
                rp_id,
                user_name,
            } => return self.find_passkey_places(&origin, rp_id.as_deref(), &user_name),
            request => match create::ItemChange::of(request) {
                Ok(change) => self.accept_item_change(change, cancelled()).await,
                Err(request) => return self.while_unlocked(*request, file, cancellation).await,
            },
        };
        Answer::from(outcome)
    }

    /// What holds a key or what it opened while it waits. It ends with the next Lock, and its answer
    /// counts only until then. What is about the content of a Vault ends as soon as any Vault goes.
    async fn while_unlocked(
        &self,
        request: RuntimeRequest,
        file: &mut Option<RequestFile>,
        cancellation: &RequestCancellation,
    ) -> Answer {
        let account_id = request.account_id().expect("it is about an Account");
        let session = match self.session(account_id) {
            Ok(session) => session,
            Err(error) => return Answer::from(Err(error)),
        };
        if matches!(
            request,
            RuntimeRequest::CreateShare { .. }
                | RuntimeRequest::CreateTeamInvitation { .. }
                | RuntimeRequest::ResendTeamInvitation { .. }
        ) && self
            .access()
            .account(account_id)
            .identity
            .as_ref()
            .is_some_and(|identity| identity.uses_desktop_server == Some(true))
        {
            return Answer::from(Err(RuntimeError::new(
                RuntimeErrorCode::AccessDenied,
                "Desktop has no public link origin",
            )));
        }
        let mut belongs_to = vec![session.alive.clone()];
        let uses_content = matches!(
            request,
            RuntimeRequest::UploadAttachment { .. }
                | RuntimeRequest::OpenImport { .. }
                | RuntimeRequest::DownloadAttachment { .. }
                | RuntimeRequest::RenameAttachment { .. }
                | RuntimeRequest::ExportVaults { .. }
                | RuntimeRequest::ItemTotp { .. }
                | RuntimeRequest::ItemTotpKey { .. }
                | RuntimeRequest::MoveItemToAccount { .. }
                | RuntimeRequest::UsePasskey { .. }
                | RuntimeRequest::FillIn { .. }
                | RuntimeRequest::CreateShare { .. }
                | RuntimeRequest::ListOwnShareLinks { .. }
                | RuntimeRequest::GiveAccess { .. }
        );
        #[cfg(feature = "mobile")]
        let uses_content = uses_content
            || matches!(
                request,
                RuntimeRequest::UsePhonePasskey { .. } | RuntimeRequest::FillInApp { .. }
            );
        belongs_to.extend(uses_content.then(|| session.transfers()));
        // A signed grant and its transfer use one route snapshot. Withdrawing
        // that route also drops a pending file read or upload before dispatch.
        let routes = matches!(
            request,
            RuntimeRequest::UploadAttachment { .. } | RuntimeRequest::DownloadAttachment { .. }
        )
        .then(|| self.access().account(account_id).routes.clone());
        let work = Box::pin(async {
            let action = self.work_with(&session, request, file, cancellation);
            if let Some(routes) = routes {
                tokio::select! {
                    biased;
                    ()=routes.ended()=>Err(RuntimeError::new(RuntimeErrorCode::Cancelled,"route withdrawn")),
                    result=action=>result,
                }
            } else {
                action.await
            }
        });
        let outcome = match &belongs_to[..] {
            [alive, transfers] => {
                alive
                    .run(cancellation, transfers.run(cancellation, work))
                    .await
            }
            _ => belongs_to[0].run(cancellation, work).await,
        };
        Answer {
            outcome,
            belongs_to,
        }
    }

    async fn work_with(
        &self,
        session: &Arc<Session>,
        request: RuntimeRequest,
        file: &mut Option<RequestFile>,
        cancellation: &RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        use RuntimeRequest as Request;
        let cancelled = || cancellation.clone();
        match request {
            Request::NoteMadePassword {
                password,
                address,
                waits_for,
                ..
            } => {
                self.note_made_password(session, password, address.as_deref(), waits_for)
                    .await
            }
            Request::ReadMadePasswords { .. } => self.made_passwords(session),
            Request::KeepDraft {
                place,
                vault_id,
                content,
                ..
            } => self.keep_draft(session, place, vault_id, &content),
            Request::ReadDraft { .. } => self.read_draft(session),
            Request::DropDraft { .. } => Ok(self.drop_draft(session)),
            #[cfg(feature = "mobile")]
            Request::ReadLoginSuggestions { .. } => Ok(suggestions::suggestions(session)),
            Request::SetQuietWebsite {
                address, is_quiet, ..
            } => self.set_quiet_website(session, &address, is_quiet).await,
            Request::ReadQuietWebsites { .. } => self.quiet_websites(session),
            Request::SetWebsiteIcons { is_on, .. } => self.set_website_icons(session, is_on).await,
            Request::NoteShownForm { address, form, .. } => {
                self.note_shown_form(session, &address, form).await
            }
            Request::UseServerLogin {
                account_id,
                item_id,
                address,
            } => {
                self.use_server_login(session, account_id, item_id, &address)
                    .await
            }
            Request::SetServerSignIn {
                address, item_id, ..
            } => {
                self.set_server_sign_in(session, &address, item_id, None)
                    .await
            }
            Request::ReadServerSignIns { .. } => self.server_sign_ins(session),
            request @ Request::FillIn { .. } => self.fill_in(session, request).await,
            #[cfg(feature = "mobile")]
            request @ Request::FillInApp { .. } => {
                self.fill_in_app(session, request, cancelled()).await
            }
            #[cfg(feature = "mobile")]
            Request::UsePhonePasskey {
                account_id,
                passkey,
            } => {
                self.use_phone_passkey(session, account_id, passkey, cancelled())
                    .await
            }
            #[cfg(feature = "mobile")]
            Request::CreatePhonePasskey {
                account_id,
                passkey,
            } => {
                self.create_phone_passkey(account_id, passkey, cancelled())
                    .await
            }
            Request::UsePasskey {
                account_id,
                passkey,
            } => self.use_passkey(session, account_id, passkey).await,
            Request::CreatePasskey {
                account_id,
                passkey,
            } => {
                self.create_passkey(session, account_id, passkey, cancelled())
                    .await
            }
            Request::ExportVaults {
                vault_ids,
                master_password,
                ..
            } => {
                self.require_password(session, &master_password).await?;
                self.export_vaults(session, &vault_ids)
            }
            Request::ItemTotp { item_id, .. } => self.item_totp(session, &item_id),
            Request::ItemTotpKey { item_id, .. } => self.item_totp_key(session, &item_id),
            Request::MoveItemToAccount {
                account_id,
                item_id,
                target_account_id,
                target_vault_id,
            } => {
                let request = move_to_account::MoveToAccount {
                    account_id,
                    item_id,
                    target_account_id,
                    target_vault_id,
                };
                self.move_item_to_account(request, cancelled()).await
            }
            Request::PrepareAccountKey {
                account_id,
                current_master_password,
                kind,
            } => {
                self.prepare_account_key(session, account_id, &current_master_password, kind)
                    .await
            }
            request @ (Request::ListItemShareLinks { .. }
            | Request::ListOwnShareLinks { .. }
            | Request::ListShareAccessLogs { .. }
            | Request::RevokeShareLink { .. }) => self.manage_share(request, cancelled()).await,
            Request::RenameAttachment {
                account_id,
                attachment_id,
                name,
                vault_id,
            } => {
                let file = (attachment_id, vault_id);
                self.rename_attachment(account_id, file, name, cancelled())
                    .await
            }
            Request::DeleteAttachment {
                account_id,
                attachment_id,
                vault_id,
            } => {
                let file = (attachment_id, vault_id);
                self.delete_attachment(account_id, file, cancelled()).await
            }
            Request::DownloadAttachment {
                account_id,
                attachment_id,
            } => {
                self.download_attachment(account_id, attachment_id, file, cancelled())
                    .await
            }
            Request::OpenImport {
                format,
                sources,
                password,
                key_file,
                ..
            } => {
                import_formats::read(
                    session,
                    file,
                    format,
                    &sources,
                    password.as_deref(),
                    key_file.as_deref(),
                )
                .await
            }
            Request::UploadAttachment {
                import_file,
                account_id,
                item_id,
                name,
                content_type,
                file_size,
                vault_id,
            } => {
                let upload = attachment::Upload {
                    import_shared: import_file.as_ref().map(|file| file.is_shared),
                    account_id,
                    item_id,
                    name,
                    content_type,
                    file_size,
                    vault_id,
                };
                if let Some(import) = import_file {
                    return self
                        .upload_import_file(upload, import, file, cancelled())
                        .await;
                }
                self.upload_attachment(upload, file, cancelled()).await
            }
            request @ (Request::RemoveTeamMember { .. }
            | Request::RemoveVaultMember { .. }
            | Request::ReplaceVaultKey { .. }) => self.request_rotation(request, cancelled()).await,
            request @ (Request::ListMyTeamInvitations { .. }
            | Request::AcceptMyTeamInvitation { .. }
            | Request::DeclineMyTeamInvitation { .. }) => {
                self.request_my_team_invitation(request, cancelled()).await
            }
            request @ (Request::CreateTeamInvitation { .. }
            | Request::CancelTeamInvitation { .. }
            | Request::ResendTeamInvitation { .. }
            | Request::SetTeamInvitationVaults { .. }) => {
                self.request_team_invitation(request, cancelled()).await
            }
            Request::GiveAccess {
                account_id,
                user_ids,
                vaults,
            } => {
                self.give_access(account_id, user_ids, vaults, cancelled())
                    .await
            }
            Request::HideFormerMember {
                account_id,
                user_id,
            } => {
                self.hide_former_member(account_id, user_id, cancelled())
                    .await
            }
            Request::ReadKeyWords {
                account_id,
                user_id,
            } => self.read_key_words(account_id, user_id, cancelled()).await,
            Request::CreateShare {
                account_id,
                item_id,
                draft,
            } => {
                self.create_share_link(account_id, item_id, draft, cancelled())
                    .await
            }
            Request::ReadTeamPage { account_id } => {
                self.read_team_page(account_id, cancelled()).await
            }
            Request::ReadCurrentUser { account_id } => {
                self.read_current_user(account_id, cancelled()).await
            }
            Request::ChangeName { account_id, name } => {
                self.change_name(account_id, &name, cancelled()).await
            }
            Request::CheckEmergencyKit {
                account_id,
                last_characters,
            } => {
                self.check_emergency_kit(account_id, &last_characters, cancelled())
                    .await
            }
            Request::ReadServerRoutes { account_id } => self.server_routes(account_id, None).await,
            Request::InspectServerRoute {
                account_id,
                address,
            } => self.server_routes(account_id, Some((address, None))).await,
            Request::ChangeServerRoute {
                account_id,
                address,
                remove,
            } => {
                self.server_routes(account_id, Some((address, Some(remove))))
                    .await
            }
            request @ (Request::ReadDeviceSessions { .. }
            | Request::RenameDeviceSession { .. }
            | Request::RevokeDeviceSession { .. }) => {
                self.request_device_sessions(request, cancelled()).await
            }
            Request::EnableTravelMode {
                account_id,
                staying_vault_ids,
            } => {
                self.enable_travel_mode(account_id, staying_vault_ids, cancelled())
                    .await
            }
            Request::DisableTravelMode {
                account_id,
                master_password,
            } => {
                self.disable_travel_mode(account_id, master_password, cancelled())
                    .await
            }
            // Everything else is for whoever manages the Team or a Vault.
            request => self.request_team_admin(request, cancelled()).await,
        }
    }

    pub(crate) fn is_closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }

    fn ensure_open(&self) -> Result<(), RuntimeError> {
        self.ensure_not_closed()?;
        if !self.ready.load(Ordering::SeqCst) {
            return Err(RuntimeError::invariant(
                "Runtime must finish opening before it accepts work",
            ));
        }
        Ok(())
    }

    fn ensure_not_closed(&self) -> Result<(), RuntimeError> {
        if self.is_closed() {
            return Err(RuntimeError::new(
                RuntimeErrorCode::RuntimeClosed,
                "Runtime has been closed",
            ));
        }
        Ok(())
    }
}

/// What a host gets, and the lifetimes that have to last until it has it.
struct Answer {
    outcome: Result<RuntimeResponse, RuntimeError>,
    belongs_to: Vec<Alive>,
}

impl From<Result<RuntimeResponse, RuntimeError>> for Answer {
    fn from(outcome: Result<RuntimeResponse, RuntimeError>) -> Self {
        Self {
            outcome,
            belongs_to: Vec::new(),
        }
    }
}

fn account_presentation(
    metadata: &crate::platform_storage::AccountMetadataDocument,
) -> AccountDisplayIdentity {
    let picture_key = picture_key(metadata.door.as_ref());
    let mut team_avatar_url = metadata.team_avatar_url.clone();
    let server_url = &metadata.normalized_server_url;
    crate::server_address::account_picture(
        &mut team_avatar_url,
        server_url,
        &metadata.routes,
        picture_key.as_deref(),
    );
    AccountDisplayIdentity {
        email: metadata.email.clone(),
        name: metadata.name.clone(),
        team_name: metadata.team_name.clone(),
        team_avatar_url,
        server_url: server_url.clone(),
        picture_key,
        uses_desktop_server: metadata.uses_desktop_server,
        secret_key_hint: metadata.secret_key_hint.clone(),
    }
}
