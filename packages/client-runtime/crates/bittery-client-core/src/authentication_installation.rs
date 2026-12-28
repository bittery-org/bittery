use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use bittery_crypto_core::{decrypt, encrypt, EncryptedData};
use std::collections::HashMap;
use time::{format_description::well_known::Rfc3339, OffsetDateTime};
use zeroize::Zeroizing;

use crate::{
    authentication::VerifiedAuthentication,
    platform_storage::{
        AccountMetadataDocument, BiometricUnlockDocument, CurrentSessionDocument,
        QuickUnlockDocument,
    },
    protocol::{AccountId, Incarnation},
    replica::TravelPolicy,
    server_address::DoorSecret,
    server_contract::EncryptedVaultKeyRequest,
    RuntimeError, RuntimeErrorCode,
};

const MASTER_UNLOCK_KEY_BYTES: usize = 32;
const NANOS_PER_MILLISECOND: i128 = 1_000_000;

/// The local evidence a full Sign-in must commit after remote authentication succeeds.
/// Master password is intentionally not representable here.
pub(crate) struct AuthenticationInstallationEvidence {
    pub(crate) uses_desktop_server: bool,
    /// The original envelope that Recovery opened and then sealed again.
    pub(crate) recovered_from: Option<String>,
    pub(crate) secret_key: Zeroizing<String>,
    pub(crate) insecure_transport_confirmed: bool,
    /// The Vault keys that this Device made or opened with the credentials, before it asked the Server
    /// for any.
    pub(crate) own_keys: Vec<EncryptedVaultKeyRequest>,
}

impl AuthenticationInstallationEvidence {
    pub(crate) fn new(secret_key: String, insecure_transport_confirmed: bool) -> Self {
        Self {
            secret_key: Zeroizing::new(secret_key),
            insecure_transport_confirmed,
            own_keys: Vec::new(),
            uses_desktop_server: false,
            recovered_from: None,
        }
    }

    pub(crate) fn with_own_keys(self, own_keys: Vec<EncryptedVaultKeyRequest>) -> Self {
        Self { own_keys, ..self }
    }
}

/// Fully prepared generation documents. Construction validates all authenticated timestamps and
/// names what Travel mode leaves here before any installation write starts.
pub(crate) struct PreparedSignIn {
    pub(crate) travel_policy: TravelPolicy,
    pub(crate) keys_on_server: KeysOnServer,
    pub(crate) metadata: AccountMetadataDocument,
    pub(crate) quick_unlock: QuickUnlockDocument,
    pub(crate) biometric_unlock: Option<NewBiometricUnlock>,
    pub(crate) current_session: CurrentSessionDocument,
    pub(crate) master_unlock_key: Zeroizing<[u8; MASTER_UNLOCK_KEY_BYTES]>,
}

/// The wrapped key of every Vault by its ID, as a sign-in answers them.
pub(crate) type KeysOnServer = HashMap<String, String>;

/// The one clock capability Account installation needs.
pub(crate) trait Clock: Send + Sync {
    fn now_ms(&self) -> Result<u64, RuntimeError>;
}

pub(crate) struct SystemClock;

#[cfg(test)]
pub(crate) struct FixedClock(pub(crate) u64);

#[cfg(test)]
impl Clock for FixedClock {
    fn now_ms(&self) -> Result<u64, RuntimeError> {
        Ok(self.0)
    }
}

#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
impl Clock for SystemClock {
    fn now_ms(&self) -> Result<u64, RuntimeError> {
        use std::time::{SystemTime, UNIX_EPOCH};

        let elapsed = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|_| {
            RuntimeError::new(
                RuntimeErrorCode::InvariantViolation,
                "System clock is before the Unix epoch",
            )
        })?;
        u64::try_from(elapsed.as_millis()).map_err(|_| {
            RuntimeError::new(
                RuntimeErrorCode::InvariantViolation,
                "System clock is outside the supported range",
            )
        })
    }
}

/// Server-authenticated material after the policy shared by Sign-in and Quick Unlock has passed.
/// The two callers add only their distinct local identity and document-installation rules.
struct ValidatedAuthentication {
    now_ms: u64,
    normalized_server_url: String,
    door: Option<DoorSecret>,
    kdf_profile: bittery_crypto_core::KdfProfile,
    master_unlock_key: Zeroizing<[u8; MASTER_UNLOCK_KEY_BYTES]>,
    token: Zeroizing<String>,
    session_id: String,
    user: crate::server_contract::LoginUserResponse,
    travel_policy: TravelPolicy,
    keys_on_server: KeysOnServer,
    expires_at_ms: u64,
}

impl ValidatedAuthentication {
    /// What is stored of the sign-in, for the Account that these documents name.
    fn prepare(
        mut self,
        metadata: AccountMetadataDocument,
        quick_unlock: QuickUnlockDocument,
        biometric_unlock: bool,
    ) -> Result<PreparedSignIn, RuntimeError> {
        let (account_id, incarnation) = (&metadata.account_id, &metadata.incarnation);
        // Another Device may have changed the credentials, and with them the master unlock key.
        let biometric_unlock = biometric_unlock
            .then(|| seal_biometric_unlock(account_id, incarnation, &self.master_unlock_key))
            .transpose()?;
        let mut current_session = CurrentSessionDocument::new(
            account_id.clone(),
            incarnation.clone(),
            std::mem::take(&mut *self.token),
            Some(self.session_id),
            self.expires_at_ms,
            Some(self.expires_at_ms),
            self.user.encrypted_private_key,
        )?;
        current_session.renew_halfway(self.now_ms);
        Ok(PreparedSignIn {
            travel_policy: self.travel_policy,
            keys_on_server: self.keys_on_server,
            metadata,
            quick_unlock,
            biometric_unlock,
            current_session,
            master_unlock_key: self.master_unlock_key,
        })
    }
}

fn validate_authenticated_session(
    verified: VerifiedAuthentication,
    pinned_kdf_profile: Option<&bittery_crypto_core::KdfProfile>,
    clock: &dyn Clock,
) -> Result<ValidatedAuthentication, RuntimeError> {
    let now_ms = clock.now_ms()?;
    bittery_crypto_core::validate_kdf_profile(&verified.kdf_profile, pinned_kdf_profile).map_err(
        |_| {
            RuntimeError::new(
                RuntimeErrorCode::AuthenticationUnavailable,
                "Authenticated KDF profile does not match the installed Account",
            )
        },
    )?;
    if verified.session_id.is_empty() {
        return Err(invalid_authenticated_session());
    }

    let mut keys_on_server = KeysOnServer::new();
    for key in verified.vault_keys {
        let is_empty = key.vault_id.is_empty() || key.encrypted_vault_key.is_empty();
        let before = keys_on_server.insert(key.vault_id, key.encrypted_vault_key);
        if is_empty || before.is_some() {
            return Err(invalid_authenticated_session());
        }
    }

    let expires_at_ms = parse_session_expiry_ms(&verified.expires_at)?;
    if expires_at_ms <= now_ms {
        return Err(RuntimeError::new(
            RuntimeErrorCode::AuthenticationUnavailable,
            "Server Session is already expired",
        ));
    }

    Ok(ValidatedAuthentication {
        now_ms,
        normalized_server_url: verified.normalized_server_url,
        door: verified.door,
        kdf_profile: verified.kdf_profile,
        master_unlock_key: verified.master_unlock_key,
        token: verified.token,
        session_id: verified.session_id,
        user: verified.user,
        travel_policy: verified.travel_mode.into(),
        keys_on_server,
        expires_at_ms,
    })
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn prepare_authenticated_installation(
    verified: VerifiedAuthentication,
    mut evidence: AuthenticationInstallationEvidence,
    account_id: AccountId,
    incarnation: Incarnation,
    previous_metadata: Option<&AccountMetadataDocument>,
    biometric_unlock: bool,
    clock: &dyn Clock,
) -> Result<PreparedSignIn, RuntimeError> {
    let authenticated = validate_authenticated_session(
        verified,
        previous_metadata.map(|metadata| &metadata.pinned_kdf_profile),
        clock,
    )?;

    let added_at_ms =
        previous_metadata.map_or(authenticated.now_ms, |metadata| metadata.added_at_ms);
    let secret_key = std::mem::take(&mut *evidence.secret_key);
    let mut metadata = AccountMetadataDocument::new(
        account_id.clone(),
        incarnation.clone(),
        authenticated.user.id.clone(),
        authenticated.user.email.clone(),
        authenticated.user.name.clone(),
        authenticated.normalized_server_url.clone(),
        authenticated.user.team_name.clone(),
        authenticated.user.team_avatar_url.clone(),
        authenticated.user.secret_key_hint.clone(),
        added_at_ms,
        authenticated.now_ms,
        evidence.insecure_transport_confirmed,
        authenticated.kdf_profile.clone(),
    )?;
    // The Server has just let somebody in with it, so it counts from now on.
    metadata.door = authenticated.door.clone();
    metadata.uses_desktop_server = (evidence.uses_desktop_server
        || metadata.normalized_server_url == crate::LOCAL_ORIGIN)
        .then_some(true);
    if let Some(known) = previous_metadata {
        if known.door == metadata.door {
            metadata.routes.clone_from(&known.routes);
        }
        if known.normalized_server_url != metadata.normalized_server_url {
            // Keep the first origin for the Replica and key observations.
            // After a key change keep only the route just authenticated.
            if known.door != metadata.door {
                metadata.routes.push(metadata.normalized_server_url.clone());
            }
            metadata
                .normalized_server_url
                .clone_from(&known.normalized_server_url);
            crate::server_address::account_picture(
                &mut metadata.team_avatar_url,
                &metadata.normalized_server_url,
                &metadata.routes,
                None,
            );
        }
    }
    let quick_unlock = QuickUnlockDocument::new(
        account_id,
        incarnation,
        secret_key,
        metadata.last_active_at_ms,
        Some(authenticated.now_ms),
    )?;
    authenticated.prepare(metadata, quick_unlock, biometric_unlock)
}

/// Validates fresh Server evidence against the exact installed generation before any Quick Unlock
/// write is allowed. The existing Replica and generation identities are intentionally absent from
/// the returned write set.
pub(crate) fn prepare_quick_unlock(
    verified: VerifiedAuthentication,
    metadata: AccountMetadataDocument,
    quick_unlock: QuickUnlockDocument,
    biometric_unlock: bool,
    clock: &dyn Clock,
) -> Result<PreparedSignIn, RuntimeError> {
    if verified.normalized_server_url != metadata.normalized_server_url
        || verified.user.id != metadata.user_id
    {
        return Err(RuntimeError::new(
            RuntimeErrorCode::AuthenticationUnavailable,
            "Authenticated Account evidence does not match the installed Account",
        ));
    }
    let mut authenticated =
        validate_authenticated_session(verified, Some(&metadata.pinned_kdf_profile), clock)?;

    let refreshed = std::mem::take(&mut authenticated.user.name);
    let refreshed_name = if refreshed.is_empty() {
        metadata.name
    } else {
        refreshed
    };
    let mut updated_metadata = AccountMetadataDocument::new(
        metadata.account_id,
        metadata.incarnation,
        metadata.user_id,
        metadata.email,
        refreshed_name,
        metadata.normalized_server_url,
        authenticated.user.team_name.take().or(metadata.team_name),
        authenticated
            .user
            .team_avatar_url
            .take()
            .or(metadata.team_avatar_url),
        // Quick Unlock reuses the installed Secret Key, so its installed hint remains authoritative.
        metadata.secret_key_hint,
        metadata.added_at_ms,
        metadata.last_active_at_ms,
        metadata.insecure_transport_confirmed,
        // Another device may have made it stronger.
        authenticated.kdf_profile.clone(),
    )?;
    updated_metadata.door = metadata.door;
    updated_metadata.routes = metadata.routes;
    updated_metadata.uses_desktop_server = metadata.uses_desktop_server;
    let updated_quick_unlock = quick_unlock.record_master_password_entry(authenticated.now_ms)?;
    authenticated.prepare(updated_metadata, updated_quick_unlock, biometric_unlock)
}

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
impl Clock for SystemClock {
    fn now_ms(&self) -> Result<u64, RuntimeError> {
        let milliseconds = js_sys::Date::now();
        if !milliseconds.is_finite() || milliseconds < 0.0 || milliseconds > u64::MAX as f64 {
            return Err(RuntimeError::new(
                RuntimeErrorCode::InvariantViolation,
                "System clock is outside the supported range",
            ));
        }

        Ok(milliseconds as u64)
    }
}

/// What biometric unlock releases, under a Device key that is made for it. It is stored only after the
/// key behind biometrics has sealed that one.
pub(crate) struct NewBiometricUnlock {
    pub(crate) account_id: AccountId,
    pub(crate) incarnation: Incarnation,
    encrypted_master_unlock_key: EncryptedData,
    pub(crate) device_key: Zeroizing<[u8; MASTER_UNLOCK_KEY_BYTES]>,
}

impl NewBiometricUnlock {
    pub(crate) fn sealed(
        &self,
        device_key: &[u8],
    ) -> Result<BiometricUnlockDocument, RuntimeError> {
        BiometricUnlockDocument::new(
            self.account_id.clone(),
            self.incarnation.clone(),
            self.encrypted_master_unlock_key.clone(),
            device_key,
        )
    }
}

pub(crate) fn seal_biometric_unlock(
    account_id: &AccountId,
    incarnation: &Incarnation,
    master_unlock_key: &[u8; MASTER_UNLOCK_KEY_BYTES],
) -> Result<NewBiometricUnlock, RuntimeError> {
    let device_key = Zeroizing::new(bittery_crypto_core::generate_encryption_key());
    Ok(NewBiometricUnlock {
        account_id: account_id.clone(),
        incarnation: incarnation.clone(),
        encrypted_master_unlock_key: wrap_master_unlock_key(master_unlock_key, &device_key)?,
        device_key,
    })
}

/// Preserves the existing plaintext and encryption format.
fn wrap_master_unlock_key(
    master_unlock_key: &[u8; MASTER_UNLOCK_KEY_BYTES],
    device_key: &[u8; MASTER_UNLOCK_KEY_BYTES],
) -> Result<EncryptedData, RuntimeError> {
    let plaintext = Zeroizing::new(BASE64.encode(master_unlock_key));
    encrypt(&plaintext, device_key).map_err(|_| {
        RuntimeError::new(
            RuntimeErrorCode::InvariantViolation,
            "Master unlock key could not be wrapped",
        )
    })
}

/// Opens only the exact standard-Base64, 32-byte form.
pub(crate) fn unwrap_master_unlock_key(
    wrapped: &EncryptedData,
    device_key: &[u8; MASTER_UNLOCK_KEY_BYTES],
) -> Result<Zeroizing<[u8; MASTER_UNLOCK_KEY_BYTES]>, RuntimeError> {
    let plaintext = Zeroizing::new(decrypt(wrapped, device_key).map_err(|_| {
        RuntimeError::new(
            RuntimeErrorCode::AuthenticationRequired,
            "Stored master unlock key is invalid",
        )
    })?);
    let decoded = Zeroizing::new(BASE64.decode(plaintext.as_bytes()).map_err(|_| {
        RuntimeError::new(
            RuntimeErrorCode::AuthenticationRequired,
            "Stored master unlock key is invalid",
        )
    })?);
    if decoded.len() != MASTER_UNLOCK_KEY_BYTES {
        return Err(RuntimeError::new(
            RuntimeErrorCode::AuthenticationRequired,
            "Stored master unlock key is invalid",
        ));
    }

    let mut master_unlock_key = Zeroizing::new([0_u8; MASTER_UNLOCK_KEY_BYTES]);
    master_unlock_key.copy_from_slice(&decoded);
    Ok(master_unlock_key)
}

/// Converts authenticated Server expiry evidence to the Runtime's millisecond clock domain.
pub(crate) fn parse_session_expiry_ms(expires_at: &str) -> Result<u64, RuntimeError> {
    let timestamp = OffsetDateTime::parse(expires_at, &Rfc3339)
        .map_err(|_| invalid_session_expiry())?
        .unix_timestamp_nanos();

    timestamp_nanos_to_ms(timestamp)
}

fn timestamp_nanos_to_ms(timestamp: i128) -> Result<u64, RuntimeError> {
    if timestamp < 0 {
        return Err(invalid_session_expiry());
    }

    u64::try_from(timestamp / NANOS_PER_MILLISECOND).map_err(|_| invalid_session_expiry())
}

fn invalid_session_expiry() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthenticationUnavailable,
        "Server Session expiry is invalid",
    )
}

fn invalid_authenticated_session() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthenticationUnavailable,
        "Authenticated Server Session material is invalid",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server_contract::{
        AuthVaultKeyResponse, LoginUserResponse, TravelModeResponse, VaultRole, VaultType,
    };

    const MUK: [u8; MASTER_UNLOCK_KEY_BYTES] = [0xA5; MASTER_UNLOCK_KEY_BYTES];
    const DEVICE_KEY: [u8; MASTER_UNLOCK_KEY_BYTES] = [0x3C; MASTER_UNLOCK_KEY_BYTES];
    const SECRET_KEY: &str = "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2";

    fn vault_key(vault_id: &str) -> AuthVaultKeyResponse {
        AuthVaultKeyResponse {
            key_version: 1,
            encrypted_vault_key: format!("wrapped-{vault_id}"),
            role: VaultRole::Owner,
            vault_icon: None,
            vault_id: vault_id.into(),
            vault_image_url: None,
            vault_name: vault_id.into(),
            vault_type: VaultType::Personal,
        }
    }

    fn verified() -> VerifiedAuthentication {
        VerifiedAuthentication {
            normalized_server_url: "https://vault.example.com".into(),
            door: None,
            kdf_profile: bittery_crypto_core::current_kdf_profile(),
            auth_key: Zeroizing::new([5; 32]),
            master_unlock_key: Zeroizing::new(MUK),
            token: Zeroizing::new("session-token".into()),
            session_id: "session-id".into(),
            expires_at: "2030-01-01T00:00:00Z".into(),
            user: LoginUserResponse {
                email: "alice@example.com".into(),
                encrypted_private_key: "encrypted-private-key".into(),
                id: "user-1".into(),
                name: "Alice".into(),
                public_key: "public-key".into(),
                secret_key_hint: "A3-A••••".into(),
                team_avatar_url: None,
                team_name: Some("Team".into()),
            },
            vault_keys: vec![vault_key("visible"), vault_key("hidden")],
            travel_mode: TravelModeResponse {
                enabled: true,
                staying_vault_ids: vec!["visible".into()],
            },
        }
    }

    fn evidence() -> AuthenticationInstallationEvidence {
        AuthenticationInstallationEvidence::new(SECRET_KEY.into(), false)
    }

    fn existing_metadata() -> AccountMetadataDocument {
        AccountMetadataDocument::new(
            AccountId::from("account"),
            Incarnation::from("generation"),
            "user-1".into(),
            "alice@example.com".into(),
            "Stored Name".into(),
            "https://vault.example.com".into(),
            Some("Stored Team".into()),
            Some("stored-avatar".into()),
            "stored-hint".into(),
            123,
            456,
            false,
            bittery_crypto_core::current_kdf_profile(),
        )
        .unwrap()
    }

    fn existing_quick_unlock() -> QuickUnlockDocument {
        QuickUnlockDocument::new(
            AccountId::from("account"),
            Incarnation::from("generation"),
            SECRET_KEY.into(),
            123,
            Some(456),
        )
        .unwrap()
    }

    #[test]
    fn wrapper_encrypts_the_standard_base64_plaintext_without_aad() {
        let wrapped = wrap_master_unlock_key(&MUK, &DEVICE_KEY).unwrap();

        assert_eq!(
            decrypt(&wrapped, &DEVICE_KEY).unwrap(),
            "paWlpaWlpaWlpaWlpaWlpaWlpaWlpaWlpaWlpaWlpaU="
        );
        assert_eq!(wrapped.algorithm, "AES-GCM-AAD-V1");
    }

    #[test]
    fn wrapped_master_unlock_key_roundtrips_exactly() {
        let wrapped = wrap_master_unlock_key(&MUK, &DEVICE_KEY).unwrap();

        assert_eq!(
            *unwrap_master_unlock_key(&wrapped, &DEVICE_KEY).unwrap(),
            MUK
        );
    }

    #[test]
    fn unwrap_rejects_malformed_base64_and_wrong_length() {
        for plaintext in ["not base64", "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=="] {
            let wrapped = encrypt(plaintext, &DEVICE_KEY).unwrap();
            let error = unwrap_master_unlock_key(&wrapped, &DEVICE_KEY).unwrap_err();
            assert_eq!(error.code, RuntimeErrorCode::AuthenticationRequired);
        }
    }

    #[test]
    fn deterministic_clock_returns_its_fixed_milliseconds() {
        assert_eq!(
            FixedClock(1_777_777_777_123).now_ms().unwrap(),
            1_777_777_777_123
        );
    }

    #[test]
    fn quick_unlock_preparation_preserves_existing_generation_and_legacy_optional_metadata() {
        let mut fresh = verified();
        fresh.user.name.clear();
        fresh.user.team_name = None;
        fresh.user.team_avatar_url = None;
        fresh.user.secret_key_hint = "changed-server-hint".into();
        fresh.user.email = "server-canonicalized@example.com".into();
        let prepared = prepare_quick_unlock(
            fresh,
            existing_metadata(),
            existing_quick_unlock(),
            false,
            &FixedClock(1_700_000_000_000),
        )
        .unwrap();

        assert_eq!(prepared.metadata.account_id, AccountId::from("account"));
        assert_eq!(
            prepared.metadata.incarnation,
            Incarnation::from("generation")
        );
        assert_eq!(prepared.metadata.name, "Stored Name");
        assert_eq!(prepared.metadata.team_name.as_deref(), Some("Stored Team"));
        assert_eq!(
            prepared.metadata.team_avatar_url.as_deref(),
            Some("stored-avatar")
        );
        assert_eq!(prepared.metadata.secret_key_hint, "stored-hint");
        assert_eq!(prepared.metadata.email, "alice@example.com");
        assert_eq!(prepared.metadata.last_active_at_ms, 456);
        assert_eq!(
            prepared.quick_unlock.last_master_password_entry_ms,
            Some(1_700_000_000_000)
        );
    }

    #[test]
    fn preparation_names_the_travel_policy_and_preserves_replacement_preferences() {
        let old = AccountMetadataDocument::new(
            AccountId::from("account"),
            Incarnation::from("old"),
            "user-1".into(),
            "old@example.com".into(),
            "Old Name".into(),
            "https://vault.example.com".into(),
            None,
            None,
            "old-hint".into(),
            123,
            456,
            false,
            bittery_crypto_core::current_kdf_profile(),
        )
        .unwrap();

        let prepared = prepare_authenticated_installation(
            verified(),
            evidence(),
            AccountId::from("account"),
            Incarnation::from("new"),
            Some(&old),
            true,
            &FixedClock(1_700_000_000_000),
        )
        .unwrap();

        assert_eq!(prepared.metadata.added_at_ms, 123);
        let biometric_unlock = prepared
            .biometric_unlock
            .expect("biometric unlock stays on");
        assert_eq!(biometric_unlock.incarnation, Incarnation::from("new"));
        assert_eq!(
            *unwrap_master_unlock_key(
                &biometric_unlock.encrypted_master_unlock_key,
                &biometric_unlock.device_key
            )
            .unwrap(),
            MUK
        );
        assert_eq!(prepared.metadata.name, "Alice");
        assert_eq!(prepared.metadata.last_active_at_ms, 1_700_000_000_000);
        assert_eq!(prepared.current_session.expires_at_ms, 1_893_456_000_000);
        assert_eq!(
            prepared.current_session.server_expires_at_ms,
            Some(1_893_456_000_000)
        );
        assert_eq!(
            prepared.travel_policy,
            TravelPolicy::Only(["visible".to_owned()].into())
        );
    }

    #[test]
    fn preparation_rejects_all_malformed_authenticated_time_and_session_evidence() {
        let mut cases = Vec::new();
        let mut empty_session = verified();
        empty_session.session_id.clear();
        cases.push(empty_session);
        let mut expired = verified();
        expired.expires_at = "2020-01-01T00:00:00Z".into();
        cases.push(expired);
        let mut malformed_expiry = verified();
        malformed_expiry.expires_at = "not-a-time".into();
        cases.push(malformed_expiry);
        for value in cases {
            let error = prepare_authenticated_installation(
                value,
                evidence(),
                AccountId::from("account"),
                Incarnation::from("generation"),
                None,
                false,
                &FixedClock(1_700_000_000_000),
            )
            .err()
            .expect("hostile authenticated evidence must fail");
            assert_eq!(error.code, RuntimeErrorCode::AuthenticationUnavailable);
        }
    }

    #[test]
    fn malformed_vault_keys_are_refused_also_for_hidden_vaults() {
        for corrupt in ["duplicate", "empty-id", "empty-key"] {
            let mut value = verified();
            match corrupt {
                "duplicate" => value.vault_keys.push(vault_key("hidden")),
                "empty-id" => value.vault_keys.push(vault_key("")),
                "empty-key" => value.vault_keys[1].encrypted_vault_key.clear(),
                _ => unreachable!(),
            }
            let error = prepare_authenticated_installation(
                value,
                evidence(),
                AccountId::from("account"),
                Incarnation::from("generation"),
                None,
                false,
                &FixedClock(1_700_000_000_000),
            )
            .err()
            .expect("malformed Vault keys must fail");
            assert_eq!(error.code, RuntimeErrorCode::AuthenticationUnavailable);
        }
    }

    #[test]
    fn replacement_rejects_a_post_proof_kdf_pin_mismatch() {
        let mut old = AccountMetadataDocument::new(
            AccountId::from("account"),
            Incarnation::from("old"),
            "user-1".into(),
            "alice@example.com".into(),
            "Alice".into(),
            "https://vault.example.com".into(),
            None,
            None,
            "hint".into(),
            1,
            2,
            false,
            bittery_crypto_core::current_kdf_profile(),
        )
        .unwrap();
        old.pinned_kdf_profile.iterations -= 1;

        let error = prepare_authenticated_installation(
            verified(),
            evidence(),
            AccountId::from("account"),
            Incarnation::from("new"),
            Some(&old),
            true,
            &FixedClock(1_700_000_000_000),
        )
        .err()
        .expect("a replacement must revalidate its installed KDF pin");
        assert_eq!(error.code, RuntimeErrorCode::AuthenticationUnavailable);
    }

    #[test]
    fn session_expiry_parses_rfc3339_into_milliseconds() {
        assert_eq!(
            parse_session_expiry_ms("1970-01-01T00:00:01.23456789Z").unwrap(),
            1_234
        );
        assert_eq!(
            parse_session_expiry_ms("1970-01-01T01:00:01.234+01:00").unwrap(),
            1_234
        );
    }

    #[test]
    fn session_expiry_rejects_malformed_and_pre_epoch_values() {
        for expires_at in [
            "2026-08-23T12:34:56",
            "not-a-date",
            "1969-12-31T23:59:59.999999999Z",
            "+999999-01-01T00:00:00Z",
        ] {
            let error = parse_session_expiry_ms(expires_at).unwrap_err();
            assert_eq!(error.code, RuntimeErrorCode::AuthenticationUnavailable);
        }

        assert_eq!(
            timestamp_nanos_to_ms(i128::MAX).unwrap_err().code,
            RuntimeErrorCode::AuthenticationUnavailable
        );
    }
}
