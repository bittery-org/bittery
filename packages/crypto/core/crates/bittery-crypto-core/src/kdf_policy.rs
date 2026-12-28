//! Canonical KDF profile policy shared with TypeScript.

use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

use crate::error::CryptoError;

const POLICY_JSON: &str = include_str!("../../../../kdf-policy.json");

/// What new Accounts get is also the least that a client accepts.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct KdfPolicy {
    schema_version: u32,
    algorithm: String,
    memory_kib: u32,
    maximum_memory_kib: u32,
    iterations: u32,
    maximum_iterations: u32,
    parallelism: u32,
}

static POLICY: LazyLock<KdfPolicy> = LazyLock::new(|| {
    serde_json::from_str(POLICY_JSON).expect("packages/crypto/kdf-policy.json must be valid")
});

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct KdfProfile {
    pub schema_version: u32,
    pub algorithm: String,
    pub memory_kib: u32,
    pub iterations: u32,
    pub parallelism: u32,
}

pub fn current_kdf_profile() -> KdfProfile {
    KdfProfile {
        schema_version: POLICY.schema_version,
        algorithm: POLICY.algorithm.clone(),
        memory_kib: POLICY.memory_kib,
        iterations: POLICY.iterations,
        parallelism: POLICY.parallelism,
    }
}

pub fn validate_kdf_profile(
    profile: &KdfProfile,
    pinned_profile: Option<&KdfProfile>,
) -> Result<(), CryptoError> {
    validate_baseline(profile)?;
    if let Some(pinned) = pinned_profile {
        validate_baseline(pinned)?;
        if profile.schema_version != pinned.schema_version {
            return Err(CryptoError::InvalidInput(
                "KDF schema version changed from pinned value".to_string(),
            ));
        }
        if profile.algorithm != pinned.algorithm {
            return Err(CryptoError::InvalidInput(
                "KDF algorithm changed from pinned value".to_string(),
            ));
        }
        if profile.memory_kib < pinned.memory_kib || profile.iterations < pinned.iterations {
            return Err(CryptoError::InvalidInput(
                "KDF work downgraded below pinned value".to_string(),
            ));
        }
    }
    Ok(())
}

pub fn is_current_kdf_profile(profile: &KdfProfile) -> bool {
    validate_baseline(profile).is_ok() && profile == &current_kdf_profile()
}

fn validate_baseline(profile: &KdfProfile) -> Result<(), CryptoError> {
    if profile.schema_version != POLICY.schema_version {
        return Err(CryptoError::InvalidInput(format!(
            "Unsupported KDF schema version: {}",
            profile.schema_version
        )));
    }
    if profile.algorithm != POLICY.algorithm {
        return Err(CryptoError::InvalidInput(format!(
            "Unsupported KDF algorithm: {}",
            profile.algorithm
        )));
    }
    // An upper bound, or a tampered challenge could ask for any amount of memory and time.
    let is_supported = (POLICY.memory_kib..=POLICY.maximum_memory_kib)
        .contains(&profile.memory_kib)
        && (POLICY.iterations..=POLICY.maximum_iterations).contains(&profile.iterations)
        && profile.parallelism == POLICY.parallelism;
    if !is_supported {
        return Err(CryptoError::InvalidInput(
            "KDF work outside supported range".to_string(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(memory_kib: u32, iterations: u32) -> KdfProfile {
        KdfProfile {
            schema_version: 2,
            algorithm: "argon2id".to_string(),
            memory_kib,
            iterations,
            parallelism: 1,
        }
    }

    #[test]
    fn canonical_policy_is_embedded() {
        assert_eq!(current_kdf_profile(), profile(49_152, 6));
        assert!(is_current_kdf_profile(&profile(49_152, 6)));
        assert!(!is_current_kdf_profile(&profile(49_152, 7)));
    }

    #[test]
    fn accepts_policy_bounds() {
        for (memory, iterations) in [(49_152, 6), (98_304, 6), (49_152, 12), (98_304, 12)] {
            assert!(validate_kdf_profile(&profile(memory, iterations), None).is_ok());
        }
    }

    #[test]
    fn rejects_work_outside_the_bounds() {
        for (memory, iterations) in [
            (0, 6),
            (49_151, 6),
            (98_305, 6),
            (u32::MAX, 6),
            (49_152, 0),
            (49_152, 5),
            (49_152, 13),
            (49_152, u32::MAX),
        ] {
            assert!(validate_kdf_profile(&profile(memory, iterations), None).is_err());
        }
        for parallelism in [0, 2, 4] {
            let mut candidate = profile(49_152, 6);
            candidate.parallelism = parallelism;
            assert!(validate_kdf_profile(&candidate, None).is_err());
        }
    }

    #[test]
    fn rejects_other_algorithms_and_schemas() {
        for algorithm in [
            "Argon2id",
            "argon2id ",
            "argon2i",
            "pbkdf2-sha256",
            "sha256",
            "",
        ] {
            let mut candidate = profile(49_152, 6);
            candidate.algorithm = algorithm.to_string();
            assert!(validate_kdf_profile(&candidate, None).is_err());
        }
        for schema_version in [0, 1, 3] {
            let mut candidate = profile(49_152, 6);
            candidate.schema_version = schema_version;
            assert!(validate_kdf_profile(&candidate, None).is_err());
        }
    }

    #[test]
    fn rejects_downgrade_from_pin() {
        let pinned = profile(65_536, 7);
        for less in [profile(49_152, 7), profile(65_536, 6), profile(98_304, 6)] {
            assert!(validate_kdf_profile(&less, Some(&pinned)).is_err());
        }
        for more in [profile(65_536, 7), profile(98_304, 7), profile(65_536, 8)] {
            assert!(validate_kdf_profile(&more, Some(&pinned)).is_ok());
        }
    }
}
