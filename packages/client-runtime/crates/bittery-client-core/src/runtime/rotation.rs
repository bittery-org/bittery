//! Ending a membership, and replacing the key of one Vault.
//!
//! Both are online commands a person waits for; nothing is queued. Losing access never depends on
//! keys. After a removal Core replaces the key of every affected Vault this Account manages. A
//! Vault where that fails stays due, which its owners and admins see.
//!
//! What the current key does not open is sealed under a key that only somebody else has. Replacing
//! the key would take it from them too, so that happens only when the person has agreed to it.
use super::changes::AccountScope;
use super::foreground_server::{AttemptFuture, ForegroundServerFlow, ServerCommandAttempt};
use super::team_admin::{invalid_answer, require_identifier};
use super::worker::session_required;
use super::*;
use crate::{
    auth_http::RotationRoute,
    platform_storage::AccountMetadataDocument,
    replica::{AuthorityVaultRecord, AuthorityVaultRole},
    server_contract::{
        PreparationPage, PreparationRecord, RemoveTeamMemberResponse, RotationPlan, RotationResult,
        StageRequest, StagedOutput, SuccessResponse,
    },
};
use bittery_crypto_core::{
    encrypt_vault_key_for_member, encrypt_vault_key_with_muk, key_rotation::generate_new_vault_key,
    re_encrypt_item, rewrap_attachment_key, AadContext, EncryptedData, ItemData,
    VaultKeyWrapContext,
};
use serde::{de::DeserializeOwned, Deserialize};
use std::marker::PhantomData;

const UNREACHABLE: RuntimeErrorCode = RuntimeErrorCode::ConnectionRequired;
/// Somebody else's write makes a plan stale. Constant writes must not keep a person waiting.
const MAX_PLANS: usize = 3;
const PAGE_RECORDS: usize = 100;

enum Replacement {
    Replaced,
    /// This many entries do not open, which is more than the person has agreed to.
    Unreadable(u32),
    /// The Vault changed while its content was sealed again.
    Stale,
}

struct RotationCommand<'a, T> {
    route: RotationRoute<'a>,
    output: PhantomData<fn() -> T>,
}

impl<T: DeserializeOwned + Send> ServerCommandAttempt for RotationCommand<'_, T> {
    type Output = T;
    fn attempt<'s>(
        &'s self,
        http: &'s AuthHttpClient<'s>,
        token: &'s str,
        cancellation: RequestCancellation,
    ) -> AttemptFuture<'s, T> {
        Box::pin(http.rotation_request(token, self.route, cancellation))
    }
}

async fn send<T: DeserializeOwned + Send>(
    flow: &mut ForegroundServerFlow<'_>,
    route: RotationRoute<'_>,
) -> Result<Option<T>, RuntimeError> {
    flow.send(&RotationCommand {
        route,
        output: PhantomData,
    })
    .await
}

/// Every step of a plan may be repeated, so one lost answer does not cost the whole plan.
async fn plan_step<T: DeserializeOwned + Send>(
    flow: &mut ForegroundServerFlow<'_>,
    route: RotationRoute<'_>,
) -> Result<Option<T>, RuntimeError> {
    match send(flow, route).await {
        Err(error)
            if matches!(
                error.code,
                RuntimeErrorCode::ConnectionRequired | RuntimeErrorCode::RetryableTransport
            ) =>
        {
            send(flow, route).await
        }
        answer => answer,
    }
}

impl Runtime {
    /// The Server ends the Session together with the membership. So Core drops the keys as well, and
    /// the person signs in again.
    pub(super) async fn leave_team(
        &self,
        account_id: AccountId,
        team_id: String,
        cancellation: &RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        require_identifier(&team_id)?;
        let alive = self.session(&account_id)?.alive.clone();
        let left = alive.run(cancellation, async {
            let mut flow =
                ForegroundServerFlow::open(self, &account_id, cancellation, UNREACHABLE).await?;
            let user_id = flow.expected.user_id.clone();
            let route = RotationRoute::RemoveTeamMember {
                team_id: &team_id,
                user_id: &user_id,
                lock_account: false,
            };
            send::<RemoveTeamMemberResponse>(&mut flow, route).await
        });
        left.await?;
        drop(alive);
        // The person has left, whatever becomes of the rest.
        let _ = self.lock(&account_id).await;
        let reason = AccountWaitingReason::ReauthenticationRequired;
        self.note_end_of_session(&account_id, reason);
        Ok(RuntimeResponse::TeamLeft { team_id })
    }

    pub(super) async fn request_rotation(
        &self,
        request: RuntimeRequest,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let account_id = request
            .account_id()
            .expect("membership requests are Account scoped")
            .clone();
        let mut flow =
            ForegroundServerFlow::open(self, &account_id, &cancellation, UNREACHABLE).await?;
        let user_id = flow.expected.user_id.clone();
        match request {
            RuntimeRequest::RemoveTeamMember {
                team_id,
                user_id: member_id,
                lock_account,
                ..
            } => {
                require_identifier(&team_id)?;
                require_identifier(&member_id)?;
                if member_id == user_id {
                    return Err(RuntimeError::invariant(
                        "Leaving a Team is a request of its own",
                    ));
                }
                let affected = send::<RemoveTeamMemberResponse>(
                    &mut flow,
                    RotationRoute::RemoveTeamMember {
                        team_id: &team_id,
                        user_id: &member_id,
                        lock_account,
                    },
                )
                .await?
                .map_or_else(Vec::new, |answer| answer.shared_vault_ids);
                let affected = with_vaults_of(&flow.expected, &member_id, affected);
                Ok(self.finish_removal(&mut flow, &member_id, affected).await)
            }
            RuntimeRequest::RemoveVaultMember {
                vault_id,
                user_id: member_id,
                ..
            } => {
                require_identifier(&vault_id)?;
                require_identifier(&member_id)?;
                send::<SuccessResponse>(
                    &mut flow,
                    RotationRoute::RemoveVaultMember {
                        vault_id: &vault_id,
                        user_id: &member_id,
                    },
                )
                .await?;
                Ok(self
                    .finish_removal(&mut flow, &member_id, vec![vault_id])
                    .await)
            }
            RuntimeRequest::ReplaceVaultKey {
                vault_id,
                accepted_unreadable,
                ..
            } => {
                require_identifier(&vault_id)?;
                let response = match self
                    .replace_vault_key(&mut flow, &vault_id, accepted_unreadable, None)
                    .await?
                {
                    Replacement::Replaced => {
                        flow.refresh_authority().await;
                        RuntimeResponse::VaultKeyReplaced { vault_id }
                    }
                    Replacement::Unreadable(count) => {
                        RuntimeResponse::VaultKeyLeavesUnreadable { vault_id, count }
                    }
                    Replacement::Stale => {
                        return Err(RuntimeError::new(
                            RuntimeErrorCode::RetryableTransport,
                            "The Vault kept changing while its key was replaced",
                        ));
                    }
                };
                Ok(response)
            }
            _ => unreachable!("only membership and key requests enter this module"),
        }
    }

    /// The Server has confirmed the removal. Nothing that happens to the keys, the Session or the
    /// lock from here on turns that into a failure.
    async fn finish_removal(
        &self,
        flow: &mut ForegroundServerFlow<'_>,
        removed_user_id: &str,
        affected: Vec<String>,
    ) -> RuntimeResponse {
        let scope = AccountScope::from(&*flow.expected);
        let removed = self.change_account(&scope, |state| {
            for vault_id in &affected {
                state.forget_member(vault_id, removed_user_id);
            }
            Ok(())
        });
        let _ = removed.await;
        let mut due = Vec::new();
        let mut members_changed = false;
        for vault_id in affected {
            if self.managed_vault(&flow.expected, &vault_id).is_some() {
                let replacing = self.replace_vault_key(flow, &vault_id, 0, Some(removed_user_id));
                match replacing.await {
                    Ok(Replacement::Replaced) => continue,
                    Err(error) if error.code == RuntimeErrorCode::VaultMembersChanged => {
                        members_changed = true;
                    }
                    _ => {}
                }
            }
            due.push(vault_id);
        }
        flow.refresh_authority().await;
        // The removal may have handed a Vault over to this Account, so its role counts as it is now.
        let (vault_ids_due, others): (Vec<_>, Vec<_>) = due
            .into_iter()
            .partition(|vault_id| self.managed_vault(&flow.expected, vault_id).is_some());
        RuntimeResponse::MemberRemoved {
            vault_ids_due,
            vaults_due_for_others: u32::try_from(others.len()).unwrap_or(u32::MAX),
            members_changed,
        }
    }

    /// A Vault hidden by Travel mode is not visible, so its key stays as it is.
    fn managed_vault(
        &self,
        expected: &AccountState,
        vault_id: &str,
    ) -> Option<AuthorityVaultRecord> {
        self.replica
            .snapshot(&expected.account_id)?
            .vault(vault_id)
            .filter(|vault| {
                matches!(
                    vault.role,
                    AuthorityVaultRole::Owner | AuthorityVaultRole::Admin
                )
            })
            .cloned()
    }

    /// `removed_user_id` is somebody who has just lost access and must not get the new key.
    async fn replace_vault_key(
        &self,
        flow: &mut ForegroundServerFlow<'_>,
        vault_id: &str,
        accepted_unreadable: u32,
        removed_user_id: Option<&str>,
    ) -> Result<Replacement, RuntimeError> {
        let vault = self
            .managed_vault(&flow.expected, vault_id)
            .ok_or_else(|| {
                RuntimeError::new(
                    RuntimeErrorCode::AccessDenied,
                    "Only the Vault owner or an admin can replace its key",
                )
            })?;
        let metadata = self
            .platform_storage
            .load_account_metadata(&flow.expected.account_id, &flow.expected.incarnation)
            .await?
            .ok_or_else(session_required)?;
        for _ in 0..MAX_PLANS {
            match self
                .run_plan(
                    flow,
                    &vault,
                    &metadata,
                    accepted_unreadable,
                    removed_user_id,
                )
                .await?
            {
                Replacement::Stale => {}
                settled => return Ok(settled),
            }
        }
        Ok(Replacement::Stale)
    }

    async fn run_plan(
        &self,
        flow: &mut ForegroundServerFlow<'_>,
        vault: &AuthorityVaultRecord,
        metadata: &AccountMetadataDocument,
        accepted_unreadable: u32,
        removed_user_id: Option<&str>,
    ) -> Result<Replacement, RuntimeError> {
        let plan: RotationPlan = plan_step(
            flow,
            RotationRoute::CreatePlan {
                vault_id: &vault.id,
            },
        )
        .await?
        .ok_or_else(|| invalid_answer("The Vault is missing"))?;
        require_identifier(&plan.id)?;
        let new_version = plan
            .expected_key_version
            .checked_add(1)
            .filter(|version| *version > 1)
            .ok_or_else(|| invalid_answer("The Vault key version is invalid"))?;

        // The plan names the wrapped key of its own version. If this Device does not know it yet, a
        // refresh may confirm it.
        let current = AuthorityVaultRecord {
            encrypted_vault_key: plan.encrypted_vault_key,
            key_version: plan.expected_key_version,
            offered_key: None,
            ..vault.clone()
        };
        let account_id = flow.expected.account_id.clone();
        if !self
            .require_snapshot(&account_id)?
            .is_key_confirmed(&current)
        {
            self.require_authority_refresh(&account_id).await?;
            flow.refresh_authority().await;
        }
        let state = self.require_snapshot(&account_id)?;
        let user_id = flow.expected.user_id.clone();
        let keys = {
            let material = &flow.session.keys;
            let old = vault_key::sealing_key(&state, &current, material)?;
            let new = Zeroizing::new(generate_new_vault_key());
            let own = encrypt_vault_key_with_muk(
                &*new,
                &*material.master_unlock_key,
                &VaultKeyWrapContext::new(&vault.id, &user_id, new_version as u64),
            )
            .map_err(|_| sealing_failed())?;
            VaultKeys {
                old,
                new,
                new_version: new_version as u64,
                own,
            }
        };

        let outputs = match self
            .wrap_for_members(
                flow,
                (&vault.id, &plan.id),
                &user_id,
                &keys,
                metadata,
                removed_user_id,
            )
            .await?
        {
            Some(outputs) => outputs,
            None => return Ok(Replacement::Stale),
        };
        for page in outputs.chunks(PAGE_RECORDS) {
            if !stage(flow, &plan.id, "member", page.to_vec()).await? {
                return Ok(Replacement::Stale);
            }
        }
        let (mut opened, mut unreadable) = (0_u32, 0_u32);
        for kind in ["item", "attachment"] {
            let mut cursor = None;
            loop {
                let Some(page) = read_page(flow, &plan.id, kind, cursor.as_deref()).await? else {
                    return Ok(Replacement::Stale);
                };
                let mut outputs = Vec::with_capacity(page.records.len());
                for record in &page.records {
                    let sealed = if kind == "item" {
                        // An older content than the one here would replace it in the whole Vault.
                        match seal_item(record, &vault.id, &keys, &state)? {
                            Some(sealed) => sealed,
                            None => return Ok(Replacement::Stale),
                        }
                    } else {
                        rewrap_attachment(record, &vault.id, &keys)?
                    };
                    opened += u32::from(sealed.opened);
                    unreadable += u32::from(!sealed.opened);
                    outputs.push(output(record.id.clone(), sealed.payload));
                }
                if !outputs.is_empty() && !stage(flow, &plan.id, kind, outputs).await? {
                    return Ok(Replacement::Stale);
                }
                cursor = page.next_cursor;
                if cursor.is_none() {
                    break;
                }
            }
        }

        // If nothing opens at all, the old key is not the key of this Vault, and a new one would lock
        // everybody out.
        if unreadable > 0 && opened == 0 {
            return Err(sealing_failed());
        }
        if unreadable > accepted_unreadable {
            return Ok(Replacement::Unreadable(unreadable));
        }

        let Some(result) =
            plan_step::<RotationResult>(flow, RotationRoute::Finalize { plan_id: &plan.id })
                .await?
        else {
            return Ok(Replacement::Stale);
        };
        if result.vault_id != vault.id || result.key_version != new_version {
            return Err(invalid_answer("The Server replaced another key"));
        }
        // Whoever has lost access knows the old key, and the Server could go on with it or never answer the
        // refresh. So nothing is sealed under that one from here on, whatever comes next.
        let scope = AccountScope::from(&*flow.expected);
        let trusted = self.change_account(&scope, |state| {
            state.trust_new_key(&vault.id, new_version, &keys.own, &*keys.new);
            Ok(())
        });
        trusted.await?;
        Ok(Replacement::Replaced)
    }

    /// Wraps the new key for every Member. `None` means that the plan is stale.
    async fn wrap_for_members(
        &self,
        flow: &mut ForegroundServerFlow<'_>,
        (vault_id, plan_id): (&str, &str),
        user_id: &str,
        keys: &VaultKeys,
        metadata: &AccountMetadataDocument,
        removed_user_id: Option<&str>,
    ) -> Result<Option<Vec<StagedOutput>>, RuntimeError> {
        let mut members = Vec::new();
        let mut cursor = None;
        loop {
            let Some(page) = read_page(flow, plan_id, "member", cursor.as_deref()).await? else {
                return Ok(None);
            };
            for record in page.records {
                let member: MemberInput = parse(&record)?;
                if member.user_id != record.id {
                    return Err(invalid_answer("The rotation plan names another Member"));
                }
                if Some(member.user_id.as_str()) == removed_user_id {
                    return Err(invalid_answer("The rotation plan names the removed Member"));
                }
                members.push((member.user_id, member.public_key));
            }
            cursor = page.next_cursor;
            if cursor.is_none() {
                break;
            }
        }
        let all = members.len();
        members.retain(|(member, _)| member != user_id);
        if members.len() == all {
            return Err(invalid_answer("The rotation plan leaves this User out"));
        }
        // Who is in the Vault says only the Server. So the new key goes to nobody whom the person has not
        // confirmed here, and in a Vault that nobody shares that is everybody else.
        let account_id = &flow.expected.account_id;
        let state = self.require_snapshot(account_id)?;
        let is_confirmed =
            |(member, _): &(String, String)| state.is_member_confirmed(vault_id, member);
        if !members.iter().all(is_confirmed) {
            let _ = self.refresh_vault_keys(account_id, flow.cancellation).await;
            return Err(members_changed());
        }
        let wrapped = |user_id: String, key: String| {
            output(user_id, serde_json::json!({ "encryptedVaultKey": key }))
        };
        let mut outputs = vec![wrapped(user_id.to_owned(), keys.own.clone())];
        for (member, public_key) in self.keys_to_use(metadata, members).await? {
            let context = VaultKeyWrapContext::new(vault_id, &member, keys.new_version);
            let key = encrypt_vault_key_for_member(&*keys.new, &public_key?, &context);
            outputs.push(wrapped(member, key.map_err(|_| sealing_failed())?));
        }
        Ok(Some(outputs))
    }
}

pub(super) fn members_changed() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::VaultMembersChanged,
        "somebody is in the Vault whom the person has not confirmed on this Device",
    )
}

struct VaultKeys {
    old: vault_key::SealingKey,
    new: Zeroizing<[u8; 32]>,
    new_version: u64,
    /// The new key for this User, bound to the master unlock key.
    own: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MemberInput {
    user_id: String,
    public_key: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ItemInput {
    id: String,
    vault_id: String,
    encrypted_data: String,
    encryption_iv: String,
    encryption_algorithm: String,
    encryption_version: i32,
    encrypted_by_user_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AttachmentInput {
    attachment_id: String,
    vault_id: String,
    uploaded_by: String,
    encrypted_attachment_key: String,
    attachment_key_iv: String,
    attachment_key_algorithm: String,
    envelope_version: u32,
}

/// The Server says where somebody was, and this Device knows it as well. A Vault that this person
/// manages needs a new key, whoever of the two names it. About all others only the Server can say
/// whether one is due.
fn with_vaults_of(state: &AccountState, member_id: &str, named: Vec<String>) -> Vec<String> {
    let here = state.vaults.values().filter(|vault| {
        let mut members = vault.members.iter();
        let is_managed = matches!(
            vault.role,
            AuthorityVaultRole::Owner | AuthorityVaultRole::Admin
        );
        is_managed && members.any(|member| member.user_id == member_id)
    });
    let here = here.map(|vault| vault.id.clone());
    let all: std::collections::BTreeSet<_> = named.into_iter().chain(here).collect();
    all.into_iter().collect()
}

/// One page of the plan. Pages move strictly forward, so reading them always ends.
async fn read_page(
    flow: &mut ForegroundServerFlow<'_>,
    plan_id: &str,
    kind: &str,
    cursor: Option<&str>,
) -> Result<Option<PreparationPage>, RuntimeError> {
    let page: Option<PreparationPage> = plan_step(
        flow,
        RotationRoute::ReadPage {
            plan_id,
            kind,
            cursor,
        },
    )
    .await?;
    if let Some(page) = &page {
        let mut previous = cursor;
        for record in &page.records {
            if previous.is_some_and(|previous| previous >= record.id.as_str()) {
                return Err(invalid_answer("The rotation plan is out of order"));
            }
            previous = Some(&record.id);
        }
        if page.next_cursor.is_some()
            && page.next_cursor.as_deref() != page.records.last().map(|record| record.id.as_str())
        {
            return Err(invalid_answer("The rotation plan has a broken cursor"));
        }
    }
    Ok(page)
}

/// Whether the plan accepted the outputs. A stale one has to be created again.
async fn stage(
    flow: &mut ForegroundServerFlow<'_>,
    plan_id: &str,
    kind: &str,
    outputs: Vec<StagedOutput>,
) -> Result<bool, RuntimeError> {
    let outputs = StageRequest { outputs };
    let stored: Option<()> = plan_step(
        flow,
        RotationRoute::Stage {
            plan_id,
            kind,
            outputs: &outputs,
        },
    )
    .await?;
    Ok(stored.is_some())
}

/// An output for one record. Content that does not open stays as it is.
struct Sealed {
    payload: serde_json::Value,
    opened: bool,
}

/// `None` when this Device has a newer content of the Item than the plan.
fn seal_item(
    record: &PreparationRecord,
    vault_id: &str,
    keys: &VaultKeys,
    state: &AccountState,
) -> Result<Option<Sealed>, RuntimeError> {
    let item: ItemInput = parse(record)?;
    if item.id != record.id || item.vault_id != vault_id {
        return Err(invalid_answer("The rotation plan names another Item"));
    }
    let here = state.item(&item.id);
    if here.is_some_and(|here| item.encryption_version < here.encryption_version) {
        return Ok(None);
    }
    let version = u64::try_from(item.encryption_version)
        .map_err(|_| invalid_answer("The rotation plan names an impossible version"))?;
    let data = ItemData {
        id: item.id.clone(),
        encrypted_data: item.encrypted_data,
        encryption_iv: item.encryption_iv,
        encryption_algorithm: item.encryption_algorithm,
        context: AadContext {
            vault_id: item.vault_id,
            entity_id: item.id,
            entity_type: "item".into(),
            version,
            user_id: item.encrypted_by_user_id,
        },
    };
    let sealed = re_encrypt_item(&data, &keys.old, &*keys.new).ok();
    let opened = sealed.is_some();
    let (encrypted_data, encryption_iv) = sealed
        .map_or((data.encrypted_data, data.encryption_iv), |sealed| {
            (sealed.encrypted_data, sealed.encryption_iv)
        });
    Ok(Some(Sealed {
        payload: serde_json::json!({
            "encryptedData": encrypted_data,
            "encryptionIv": encryption_iv,
            "encryptionAlgorithm": data.encryption_algorithm,
        }),
        opened,
    }))
}

/// Only the wrapped file key changes. Its context, with the envelope version, stays the same.
fn rewrap_attachment(
    record: &PreparationRecord,
    vault_id: &str,
    keys: &VaultKeys,
) -> Result<Sealed, RuntimeError> {
    let attachment: AttachmentInput = parse(record)?;
    if attachment.attachment_id != record.id || attachment.vault_id != vault_id {
        return Err(invalid_answer("The rotation plan names another Attachment"));
    }
    let context = AadContext {
        vault_id: attachment.vault_id,
        entity_id: attachment.attachment_id,
        entity_type: "attachment_key".into(),
        version: attachment.envelope_version.into(),
        user_id: attachment.uploaded_by,
    };
    let current = EncryptedData {
        ciphertext: attachment.encrypted_attachment_key,
        iv: attachment.attachment_key_iv,
        algorithm: attachment.attachment_key_algorithm,
    };
    let wrapped = rewrap_attachment_key(&current, &keys.old, &*keys.new, &context, &context).ok();
    let opened = wrapped.is_some();
    let wrapped = wrapped.unwrap_or(current);
    Ok(Sealed {
        payload: serde_json::json!({
            "encryptedAttachmentKey": wrapped.ciphertext,
            "attachmentKeyIv": wrapped.iv,
            "attachmentKeyAlgorithm": wrapped.algorithm,
            "envelopeVersion": attachment.envelope_version,
        }),
        opened,
    })
}

fn parse<T: DeserializeOwned>(record: &PreparationRecord) -> Result<T, RuntimeError> {
    serde_json::from_str(&record.payload)
        .map_err(|_| invalid_answer("The rotation plan has an invalid record"))
}

fn output(id: String, payload: serde_json::Value) -> StagedOutput {
    StagedOutput {
        id,
        payload: payload.to_string(),
    }
}

fn sealing_failed() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::InvariantViolation,
        "The Vault content could not be sealed under a new key",
    )
}
