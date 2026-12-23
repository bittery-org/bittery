use crate::{
    protocol::Incarnation, AccountId, RequestCancellation, RuntimeError, RuntimeErrorCode,
};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum ForegroundAttachmentTarget {
    VaultExport {
        vault_ids: Vec<String>,
    },
    Item {
        vault_id: String,
        item_id: String,
    },
    Attachment {
        vault_id: String,
        attachment_id: String,
    },
}
type ScopeKey = (AccountId, Incarnation, Option<ForegroundAttachmentTarget>);
// Native callbacks may cross Runtime threads; the WASM Runtime and its host ports stay on
// their owning Worker. Keep the same registration/notification owner on both platforms.
#[cfg(not(target_arch = "wasm32"))]
type RetirementCallback = Arc<dyn Fn() + Send + Sync>;
#[cfg(target_arch = "wasm32")]
type RetirementCallback = Arc<dyn Fn()>;
#[cfg(test)]
type PublicationAdmissionHook = Arc<Mutex<Option<Arc<dyn Fn() + Send + Sync>>>>;
#[cfg(test)]
type FinalizationAdmissionHook = Arc<Mutex<Option<Arc<dyn Fn() + Send + Sync>>>>;

#[derive(Default)]
pub(super) struct ForegroundAttachmentRegistry {
    state: Arc<Mutex<RegistryState>>,
    #[cfg(test)]
    before_publication_admission: PublicationAdmissionHook,
    #[cfg(test)]
    before_finalization_admission: FinalizationAdmissionHook,
}

#[derive(Default)]
struct RegistryState {
    scopes: HashMap<ScopeKey, Arc<ForegroundAttachmentScope>>,
    /// Cancelled because the visible Vaults changed. Lock and a Travel command wait until they are
    /// gone.
    ended: Vec<(AccountId, Arc<ForegroundAttachmentScope>)>,
    invitation_leases: HashMap<String, InvitationContinuationLease>,
    account_fences: HashMap<AccountId, usize>,
    global_fences: usize,
}

const MAX_INVITATION_LEASES_PER_ACCOUNT: usize = 16;
const INVITATION_LEASE_MS: u64 = 10 * 60 * 1_000;

#[derive(Clone)]
pub(super) struct InvitationLeaseBinding {
    pub(super) account_id: AccountId,
    pub(super) incarnation: Incarnation,
    pub(super) lock_epoch: u64,
    pub(super) team_id: String,
    pub(super) invitation_id: String,
    pub(super) email: String,
    pub(super) role: crate::server_contract::TeamRole,
    pub(super) recipient_user_id: String,
    pub(super) public_key: String,
}

struct InvitationContinuationLease {
    binding: InvitationLeaseBinding,
    deadline_ms: u64,
    reserved_by: Option<RequestCancellation>,
}

impl RegistryState {
    fn is_retiring(&self, account_id: &AccountId) -> bool {
        self.global_fences > 0 || self.account_fences.get(account_id).copied().unwrap_or(0) > 0
    }

    fn scopes_of(&self, account_id: Option<&AccountId>) -> Vec<Arc<ForegroundAttachmentScope>> {
        let of =
            |candidate: &AccountId| account_id.is_none_or(|account_id| account_id == candidate);
        let current = self.scopes.iter().filter(|(key, _)| of(&key.0));
        let ended = self.ended.iter().filter(|(account, _)| of(account));
        current
            .map(|(_, scope)| Arc::clone(scope))
            .chain(ended.map(|(_, scope)| Arc::clone(scope)))
            .collect()
    }
}

#[derive(Default)]
struct ForegroundAttachmentScope {
    state: Mutex<ScopeState>,
    drained: tokio::sync::Notify,
}

#[derive(Default)]
struct ScopeState {
    next_id: u64,
    active: HashMap<u64, ForegroundRegistration>,
    publications: usize,
    publication_fenced: bool,
}

struct ForegroundRegistration {
    cancellation: RequestCancellation,
    retirement: Option<RetirementCallback>,
}

pub(super) struct ForegroundAttachmentGuard {
    registry: Arc<Mutex<RegistryState>>,
    key: ScopeKey,
    scope: Arc<ForegroundAttachmentScope>,
    id: u64,
}

pub(super) struct ForegroundAttachmentPublication {
    registry: Arc<Mutex<RegistryState>>,
    key: ScopeKey,
    scope: Arc<ForegroundAttachmentScope>,
    #[cfg(test)]
    before_admission: PublicationAdmissionHook,
}

pub(super) struct AccountForegroundRetirement<'a> {
    registry: &'a ForegroundAttachmentRegistry,
    account_id: AccountId,
    scopes: Vec<Arc<ForegroundAttachmentScope>>,
}

pub(super) struct DeviceForegroundRetirement<'a> {
    registry: &'a ForegroundAttachmentRegistry,
    scopes: Vec<Arc<ForegroundAttachmentScope>>,
}

impl ForegroundAttachmentRegistry {
    pub(super) fn require_invitation_lease_capacity(
        &self,
        account_id: &AccountId,
        now_ms: u64,
    ) -> Result<(), RuntimeError> {
        let mut registry = self
            .state
            .lock()
            .expect("foreground registry lock poisoned");
        expire_invitation_leases(&mut registry, now_ms);
        if registry.is_retiring(account_id)
            || registry
                .invitation_leases
                .values()
                .filter(|lease| &lease.binding.account_id == account_id)
                .count()
                >= MAX_INVITATION_LEASES_PER_ACCOUNT
        {
            return Err(invitation_lease_refused(
                "Invitation continuation limit reached",
            ));
        }
        Ok(())
    }

    pub(super) fn issue_invitation_lease(
        &self,
        binding: InvitationLeaseBinding,
        now_ms: u64,
    ) -> Result<String, RuntimeError> {
        let mut registry = self
            .state
            .lock()
            .expect("foreground registry lock poisoned");
        expire_invitation_leases(&mut registry, now_ms);
        if registry.is_retiring(&binding.account_id) {
            return Err(cancelled());
        }
        if registry.invitation_leases.values().any(|lease| {
            lease.binding.account_id == binding.account_id
                && lease.binding.invitation_id == binding.invitation_id
        }) {
            return Err(invitation_lease_refused(
                "Invitation already has a continuation",
            ));
        }
        if registry
            .invitation_leases
            .values()
            .filter(|lease| lease.binding.account_id == binding.account_id)
            .count()
            >= MAX_INVITATION_LEASES_PER_ACCOUNT
        {
            return Err(invitation_lease_refused(
                "Invitation continuation limit reached",
            ));
        }
        let deadline_ms = now_ms.checked_add(INVITATION_LEASE_MS).ok_or_else(|| {
            invitation_lease_refused("Invitation continuation deadline overflowed")
        })?;
        let mut id = bittery_crypto_core::generate_uuid();
        while registry.invitation_leases.contains_key(&id) {
            id = bittery_crypto_core::generate_uuid();
        }
        registry.invitation_leases.insert(
            id.clone(),
            InvitationContinuationLease {
                binding,
                deadline_ms,
                reserved_by: None,
            },
        );
        Ok(id)
    }

    pub(super) fn reserve_invitation_lease(
        &self,
        account_id: &AccountId,
        incarnation: &Incarnation,
        lock_epoch: u64,
        id: &str,
        now_ms: u64,
        cancellation: RequestCancellation,
    ) -> Result<InvitationLeaseBinding, RuntimeError> {
        let mut registry = self
            .state
            .lock()
            .expect("foreground registry lock poisoned");
        expire_invitation_leases(&mut registry, now_ms);
        if registry.is_retiring(account_id) {
            return Err(cancelled());
        }
        let lease = registry
            .invitation_leases
            .get_mut(id)
            .ok_or_else(|| invitation_lease_refused("Invitation continuation is unavailable"))?;
        if &lease.binding.account_id != account_id
            || &lease.binding.incarnation != incarnation
            || lease.binding.lock_epoch != lock_epoch
            || lease.reserved_by.is_some()
        {
            return Err(invitation_lease_refused(
                "Invitation continuation is unavailable",
            ));
        }
        lease.reserved_by = Some(cancellation);
        Ok(lease.binding.clone())
    }

    pub(super) fn invitation_lease_reserved(
        &self,
        account_id: &AccountId,
        incarnation: &Incarnation,
        lock_epoch: u64,
        id: &str,
        now_ms: u64,
    ) -> Result<(), RuntimeError> {
        let mut registry = self
            .state
            .lock()
            .expect("foreground registry lock poisoned");
        expire_invitation_leases(&mut registry, now_ms);
        if registry.is_retiring(account_id)
            || !registry.invitation_leases.get(id).is_some_and(|lease| {
                &lease.binding.account_id == account_id
                    && &lease.binding.incarnation == incarnation
                    && lease.binding.lock_epoch == lock_epoch
                    && lease.reserved_by.is_some()
            })
        {
            return Err(cancelled());
        }
        Ok(())
    }

    pub(super) fn finish_invitation_lease(&self, id: &str, restore: bool, now_ms: u64) {
        let mut registry = self
            .state
            .lock()
            .expect("foreground registry lock poisoned");
        expire_invitation_leases(&mut registry, now_ms);
        if restore {
            if let Some(lease) = registry.invitation_leases.get_mut(id) {
                lease.reserved_by = None;
            }
        } else {
            registry.invitation_leases.remove(id);
        }
    }

    pub(super) fn release_invitation_lease(
        &self,
        account_id: &AccountId,
        incarnation: &Incarnation,
        lock_epoch: u64,
        id: &str,
    ) {
        let mut registry = self
            .state
            .lock()
            .expect("foreground registry lock poisoned");
        if registry.invitation_leases.get(id).is_some_and(|lease| {
            &lease.binding.account_id == account_id
                && &lease.binding.incarnation == incarnation
                && lease.binding.lock_epoch == lock_epoch
        }) {
            if let Some(lease) = registry.invitation_leases.remove(id) {
                if let Some(cancellation) = lease.reserved_by {
                    cancellation.cancel();
                }
            }
        }
    }

    /// Background admission must also observe the fence while lifecycle is draining current work,
    /// before the later Account access/teardown state has been published.
    pub(super) fn is_retiring(&self, account_id: &AccountId) -> bool {
        let registry = self
            .state
            .lock()
            .expect("foreground Attachment registry lock poisoned");
        registry.is_retiring(account_id)
    }

    pub(super) fn register(
        &self,
        account_id: &AccountId,
        incarnation: &Incarnation,
        cancellation: RequestCancellation,
    ) -> Result<ForegroundAttachmentGuard, RuntimeError> {
        let mut registry = self
            .state
            .lock()
            .expect("foreground Attachment registry lock poisoned");
        if registry.is_retiring(account_id) {
            return Err(cancelled());
        }
        self.register_scope(
            account_id,
            incarnation.clone(),
            None,
            cancellation,
            None,
            &mut registry,
        )
    }

    fn register_scope(
        &self,
        account_id: &AccountId,
        incarnation: Incarnation,
        target: Option<ForegroundAttachmentTarget>,
        cancellation: RequestCancellation,
        retirement: Option<RetirementCallback>,
        registry: &mut RegistryState,
    ) -> Result<ForegroundAttachmentGuard, RuntimeError> {
        let key = (account_id.clone(), incarnation, target);
        let scope = registry
            .scopes
            .entry(key.clone())
            .or_insert_with(|| Arc::new(ForegroundAttachmentScope::default()))
            .clone();
        let mut state = scope
            .state
            .lock()
            .expect("foreground Attachment scope lock poisoned");
        let id = state.next_id;
        state.next_id = state.next_id.checked_add(1).ok_or_else(|| {
            RuntimeError::new(
                RuntimeErrorCode::InvariantViolation,
                "foreground Attachment registration identity exhausted",
            )
        })?;
        state.active.insert(
            id,
            ForegroundRegistration {
                cancellation,
                retirement,
            },
        );
        drop(state);
        Ok(ForegroundAttachmentGuard {
            registry: Arc::clone(&self.state),
            key,
            scope,
            id,
        })
    }

    pub(super) fn register_target(
        &self,
        account_id: &AccountId,
        incarnation: &Incarnation,
        target: ForegroundAttachmentTarget,
        cancellation: RequestCancellation,
    ) -> Result<ForegroundAttachmentGuard, RuntimeError> {
        self.register_target_inner(account_id, incarnation, target, cancellation, None)
    }

    /// The callback belongs to this same registration and is installed before retirement can see it.
    pub(super) fn register_target_with_retirement(
        &self,
        account_id: &AccountId,
        incarnation: &Incarnation,
        target: ForegroundAttachmentTarget,
        cancellation: RequestCancellation,
        retirement: RetirementCallback,
    ) -> Result<ForegroundAttachmentGuard, RuntimeError> {
        self.register_target_inner(
            account_id,
            incarnation,
            target,
            cancellation,
            Some(retirement),
        )
    }

    fn register_target_inner(
        &self,
        account_id: &AccountId,
        incarnation: &Incarnation,
        target: ForegroundAttachmentTarget,
        cancellation: RequestCancellation,
        retirement: Option<RetirementCallback>,
    ) -> Result<ForegroundAttachmentGuard, RuntimeError> {
        let mut registry = self
            .state
            .lock()
            .expect("foreground Attachment registry lock poisoned");
        if registry.is_retiring(account_id) {
            return Err(cancelled());
        }
        self.register_scope(
            account_id,
            incarnation.clone(),
            Some(target),
            cancellation,
            retirement,
            &mut registry,
        )
    }

    /// Vaults disappeared from this Account. Every transfer and Export of it ends without a result,
    /// and new ones may start at once. This never waits, because such work may have caused it.
    pub(super) fn end_running_work(&self, account_id: &AccountId) {
        let scopes = {
            let mut registry = self
                .state
                .lock()
                .expect("foreground Attachment registry lock poisoned");
            let ended: Vec<_> = registry
                .scopes
                .extract_if(|(account, _, target), _| account == account_id && target.is_some())
                .map(|(_, scope)| scope)
                .collect();
            fence_scopes(&ended);
            registry.ended.retain(|(_, scope)| !scope.is_idle());
            registry.ended.extend(
                ended
                    .iter()
                    .map(|scope| (account_id.clone(), Arc::clone(scope))),
            );
            ended
        };
        cancel_scopes(&scopes);
        notify_retirement(&scopes);
    }

    /// Waits until the hosts gave back everything that `end_running_work` ended, such as the file of
    /// an Export. The caller must not hold Account execution, because such work may need it to end.
    pub(super) async fn ended_work_is_gone(&self, account_id: &AccountId) {
        let ended: Vec<_> = {
            let registry = self
                .state
                .lock()
                .expect("foreground Attachment registry lock poisoned");
            let ended = registry.ended.iter();
            ended
                .filter(|(account, _)| account == account_id)
                .map(|(_, scope)| Arc::clone(scope))
                .collect()
        };
        drain_scopes(&ended).await;
    }

    pub(super) fn begin_account_retirement(
        &self,
        account_id: &AccountId,
    ) -> AccountForegroundRetirement<'_> {
        let scopes = {
            let mut registry = self
                .state
                .lock()
                .expect("foreground Attachment registry lock poisoned");
            *registry
                .account_fences
                .entry(account_id.clone())
                .or_default() += 1;
            registry.invitation_leases.retain(|_, lease| {
                if &lease.binding.account_id != account_id {
                    return true;
                }
                if let Some(cancellation) = &lease.reserved_by {
                    cancellation.cancel();
                }
                false
            });
            let scopes = registry.scopes_of(Some(account_id));
            fence_scopes(&scopes);
            scopes
        };
        cancel_scopes(&scopes);
        AccountForegroundRetirement {
            registry: self,
            account_id: account_id.clone(),
            scopes,
        }
    }

    pub(super) fn begin_accounts_retirement(
        &self,
        account_ids: &[AccountId],
    ) -> Vec<AccountForegroundRetirement<'_>> {
        account_ids
            .iter()
            .map(|account_id| self.begin_account_retirement(account_id))
            .collect()
    }

    pub(super) fn begin_device_retirement(&self) -> DeviceForegroundRetirement<'_> {
        let scopes = {
            let mut registry = self
                .state
                .lock()
                .expect("foreground Attachment registry lock poisoned");
            registry.global_fences += 1;
            for lease in registry.invitation_leases.values() {
                if let Some(cancellation) = &lease.reserved_by {
                    cancellation.cancel();
                }
            }
            registry.invitation_leases.clear();
            let scopes = registry.scopes_of(None);
            fence_scopes(&scopes);
            scopes
        };
        cancel_scopes(&scopes);
        DeviceForegroundRetirement {
            registry: self,
            scopes,
        }
    }

    pub(super) async fn fence_all_and_drain(&self) {
        let scopes = {
            let mut registry = self
                .state
                .lock()
                .expect("foreground Attachment registry lock poisoned");
            registry.global_fences = registry.global_fences.saturating_add(1);
            for lease in registry.invitation_leases.values() {
                if let Some(cancellation) = &lease.reserved_by {
                    cancellation.cancel();
                }
            }
            registry.invitation_leases.clear();
            let scopes = registry.scopes_of(None);
            fence_scopes(&scopes);
            scopes
        };
        cancel_scopes(&scopes);
        drain_scopes(&scopes).await;
    }

    pub(super) fn publication(
        &self,
        guard: &ForegroundAttachmentGuard,
    ) -> ForegroundAttachmentPublication {
        let _registry = self
            .state
            .lock()
            .expect("foreground Attachment registry lock poisoned");
        let mut state = guard
            .scope
            .state
            .lock()
            .expect("foreground Attachment scope lock poisoned");
        state.publications += 1;
        ForegroundAttachmentPublication {
            registry: Arc::clone(&self.state),
            key: guard.key.clone(),
            scope: Arc::clone(&guard.scope),
            #[cfg(test)]
            before_admission: Arc::clone(&self.before_publication_admission),
        }
    }

    #[cfg(test)]
    pub(super) fn before_finalization_admission(&self) {
        if let Some(hook) = self
            .before_finalization_admission
            .lock()
            .expect("foreground Attachment finalization hook lock poisoned")
            .clone()
        {
            hook();
        }
    }

    /// Atomically admits an irreversible foreground sink finalization against Account and Device
    /// lifecycle intent. The request's existing guard remains active across the admitted callback,
    /// so a lifecycle that loses this race drains it before retiring keys or authority.
    pub(super) fn admit_finalization(
        &self,
        guard: &ForegroundAttachmentGuard,
        cancellation: &RequestCancellation,
    ) -> bool {
        let registry = self
            .state
            .lock()
            .expect("foreground Attachment registry lock poisoned");
        let state = guard
            .scope
            .state
            .lock()
            .expect("foreground Attachment scope lock poisoned");
        registry.global_fences == 0 && !state.publication_fenced && !cancellation.is_cancelled()
    }

    #[cfg(test)]
    pub(super) fn set_before_publication_admission_hook(
        &self,
        hook: Option<Arc<dyn Fn() + Send + Sync>>,
    ) {
        *self
            .before_publication_admission
            .lock()
            .expect("foreground Attachment publication hook lock poisoned") = hook;
    }

    #[cfg(test)]
    pub(super) fn set_before_finalization_admission_hook(
        &self,
        hook: Option<Arc<dyn Fn() + Send + Sync>>,
    ) {
        *self
            .before_finalization_admission
            .lock()
            .expect("foreground Attachment finalization hook lock poisoned") = hook;
    }
}

impl ForegroundAttachmentPublication {
    #[cfg(test)]
    pub(super) fn before_admission(&self) {
        let hook = self
            .before_admission
            .lock()
            .expect("foreground Attachment publication hook lock poisoned")
            .clone();
        if let Some(hook) = hook {
            hook();
        }
    }

    /// Linearizes callback begin against lifecycle intent. Once admitted, the callback owns only
    /// copied projection and observer data, so lifecycle neither waits for it nor holds this lock
    /// while host code runs.
    pub(super) fn begin(&self) -> bool {
        let _registry = self
            .registry
            .lock()
            .expect("foreground Attachment registry lock poisoned");
        let state = self
            .scope
            .state
            .lock()
            .expect("foreground Attachment scope lock poisoned");
        !state.publication_fenced
    }
}

impl Clone for ForegroundAttachmentPublication {
    fn clone(&self) -> Self {
        let _registry = self
            .registry
            .lock()
            .expect("foreground Attachment registry lock poisoned");
        self.scope
            .state
            .lock()
            .expect("foreground Attachment scope lock poisoned")
            .publications += 1;
        Self {
            registry: Arc::clone(&self.registry),
            key: self.key.clone(),
            scope: Arc::clone(&self.scope),
            #[cfg(test)]
            before_admission: Arc::clone(&self.before_admission),
        }
    }
}

impl Drop for ForegroundAttachmentPublication {
    fn drop(&mut self) {
        let mut registry = self
            .registry
            .lock()
            .expect("foreground Attachment registry lock poisoned");
        let mut state = self
            .scope
            .state
            .lock()
            .expect("foreground Attachment scope lock poisoned");
        state.publications = state
            .publications
            .checked_sub(1)
            .expect("foreground Attachment publication was registered");
        let idle = state.active.is_empty() && state.publications == 0;
        drop(state);
        remove_idle_scope(&mut registry, &self.key, &self.scope, idle);
    }
}

impl AccountForegroundRetirement<'_> {
    /// First-fence handoff: no native, publication or registry lock may be held here.
    pub(super) fn notify_retirement(&self) {
        notify_retirement(&self.scopes);
    }

    pub(super) async fn drain(&self) {
        drain_scopes(&self.scopes).await;
    }
}

impl DeviceForegroundRetirement<'_> {
    pub(super) async fn drain(&self) {
        drain_scopes(&self.scopes).await;
    }
}

impl Drop for DeviceForegroundRetirement<'_> {
    fn drop(&mut self) {
        let mut registry = self
            .registry
            .state
            .lock()
            .expect("foreground Attachment registry lock poisoned");
        registry.global_fences = registry
            .global_fences
            .checked_sub(1)
            .expect("foreground Attachment Device retirement was registered");
        let drained: HashSet<_> = self.scopes.iter().map(Arc::as_ptr).collect();
        registry
            .scopes
            .retain(|_, scope| !drained.contains(&Arc::as_ptr(scope)));
    }
}

impl Drop for AccountForegroundRetirement<'_> {
    fn drop(&mut self) {
        let mut registry = self
            .registry
            .state
            .lock()
            .expect("foreground Attachment registry lock poisoned");
        let remaining = registry
            .account_fences
            .get_mut(&self.account_id)
            .expect("foreground Attachment Account retirement was registered");
        *remaining -= 1;
        if *remaining == 0 {
            registry.account_fences.remove(&self.account_id);
            let drained: HashSet<_> = self.scopes.iter().map(Arc::as_ptr).collect();
            registry.scopes.retain(|(account_id, _, _), scope| {
                account_id != &self.account_id || !drained.contains(&Arc::as_ptr(scope))
            });
        }
    }
}

impl Drop for ForegroundAttachmentGuard {
    fn drop(&mut self) {
        let mut registry = self
            .registry
            .lock()
            .expect("foreground Attachment registry lock poisoned");
        let mut state = self
            .scope
            .state
            .lock()
            .expect("foreground Attachment scope lock poisoned");
        let removed = state.active.remove(&self.id).is_some();
        let empty = removed && state.active.is_empty();
        drop(state);
        let idle = empty && state_publications(&self.scope) == 0;
        remove_idle_scope(&mut registry, &self.key, &self.scope, idle);
        drop(registry);
        if empty {
            self.scope.drained.notify_waiters();
        }
    }
}

impl ForegroundAttachmentScope {
    fn is_idle(&self) -> bool {
        let state = self
            .state
            .lock()
            .expect("foreground Attachment scope lock poisoned");
        state.active.is_empty()
    }
}

fn state_publications(scope: &ForegroundAttachmentScope) -> usize {
    scope
        .state
        .lock()
        .expect("foreground Attachment scope lock poisoned")
        .publications
}

fn remove_idle_scope(
    registry: &mut RegistryState,
    key: &ScopeKey,
    scope: &Arc<ForegroundAttachmentScope>,
    idle: bool,
) {
    if idle
        && registry.global_fences == 0
        && registry.account_fences.get(&key.0).copied().unwrap_or(0) == 0
        && registry
            .scopes
            .get(key)
            .is_some_and(|candidate| Arc::ptr_eq(candidate, scope))
    {
        registry.scopes.remove(key);
    }
}

fn expire_invitation_leases(registry: &mut RegistryState, now_ms: u64) {
    registry.invitation_leases.retain(|_, lease| {
        if lease.deadline_ms > now_ms {
            return true;
        }
        if let Some(cancellation) = &lease.reserved_by {
            cancellation.cancel();
        }
        false
    });
}

fn invitation_lease_refused(message: &str) -> RuntimeError {
    RuntimeError::new(RuntimeErrorCode::AuthenticationUnavailable, message)
}

#[cfg(test)]
impl ForegroundAttachmentRegistry {
    pub(super) fn scope_count(&self) -> usize {
        self.state
            .lock()
            .expect("foreground Attachment registry lock poisoned")
            .scopes
            .len()
    }
}

fn cancel_scopes(scopes: &[Arc<ForegroundAttachmentScope>]) {
    let cancellations = scopes
        .iter()
        .flat_map(|scope| {
            scope
                .state
                .lock()
                .expect("foreground Attachment scope lock poisoned")
                .active
                .values()
                .map(|registration| registration.cancellation.clone())
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    for cancellation in cancellations {
        cancellation.cancel();
    }
}

fn fence_scopes(scopes: &[Arc<ForegroundAttachmentScope>]) {
    for scope in scopes {
        scope
            .state
            .lock()
            .expect("foreground Attachment scope lock poisoned")
            .publication_fenced = true;
    }
}

fn notify_retirement(scopes: &[Arc<ForegroundAttachmentScope>]) {
    let callbacks: Vec<_> = scopes
        .iter()
        .flat_map(|scope| {
            let mut state = scope
                .state
                .lock()
                .expect("foreground Attachment scope lock poisoned");
            state
                .active
                .values_mut()
                .filter_map(|registration| {
                    registration
                        .cancellation
                        .is_cancelled()
                        .then(|| registration.retirement.take())
                        .flatten()
                })
                .collect::<Vec<_>>()
        })
        .collect();
    // Never call foreign code under registry, scope, native authority or publication locks.
    for callback in callbacks {
        callback();
    }
}

async fn drain_scopes(scopes: &[Arc<ForegroundAttachmentScope>]) {
    notify_retirement(scopes);
    for scope in scopes {
        loop {
            let drained = scope.drained.notified();
            let should_wait = {
                let state = scope
                    .state
                    .lock()
                    .expect("foreground Attachment scope lock poisoned");
                !state.active.is_empty()
            };
            if !should_wait {
                break;
            }
            drained.await;
        }
    }
}

fn cancelled() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::Cancelled,
        "foreground Attachment work was cancelled by Account lifecycle",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn work_that_lost_its_vault_ends_and_lock_still_waits_for_it() {
        let registry = ForegroundAttachmentRegistry::default();
        let account = AccountId::from("account");
        let incarnation = Incarnation::from("incarnation");
        let target = ForegroundAttachmentTarget::VaultExport { vault_ids: vec![] };
        let register = |cancellation: &RequestCancellation| {
            registry.register_target(&account, &incarnation, target.clone(), cancellation.clone())
        };
        let (transfer, sync) = (RequestCancellation::new(), RequestCancellation::new());
        let running = register(&transfer).unwrap();
        let _sync = registry
            .register(&account, &incarnation, sync.clone())
            .unwrap();
        let publication = registry.publication(&running);

        registry.end_running_work(&account);

        assert!(transfer.is_cancelled() && !sync.is_cancelled());
        assert!(!publication.begin());
        let next = register(&RequestCancellation::new()).unwrap();
        assert!(registry.publication(&next).begin());
        drop((next, _sync));
        let lock = registry.begin_account_retirement(&account);
        let mut drained = std::pin::pin!(lock.drain());
        assert!(futures_poll_once(drained.as_mut()).await.is_none());
        drop(running);
        drained.await;
    }

    async fn futures_poll_once(
        mut future: std::pin::Pin<&mut impl std::future::Future<Output = ()>>,
    ) -> Option<()> {
        std::future::poll_fn(|context| {
            std::task::Poll::Ready(match future.as_mut().poll(context) {
                std::task::Poll::Ready(()) => Some(()),
                std::task::Poll::Pending => None,
            })
        })
        .await
    }
}
