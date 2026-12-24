//! All hosts use the same mandatory recipient-key policy; no Server read creates verification.
use super::changes::AccountScope;
use super::*;
use bittery_crypto_core::{
    decrypt,
    rsa::{rsa_public_key_fingerprint, rsa_public_key_from_private},
    EncryptedData,
};

impl Runtime {
    pub(super) async fn request_recipient_key(
        &self,
        session: &Session,
        request: RuntimeRequest,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let AccountScope {
            account_id,
            incarnation,
            lock_epoch,
        } = &session.scope;
        let current_scope =
            serde_json::to_string(&(account_id.as_str(), incarnation.as_str(), lock_epoch))
                .expect("scope serialization is infallible");
        match &request {
            RuntimeRequest::VerifyRecipientKey { scope, .. }
            | RuntimeRequest::VerifiedRecipientKey { scope, .. }
                if scope != &current_scope =>
            {
                return Err(super::session::ended_meanwhile());
            }
            _ => {}
        }
        let metadata = self
            .platform_storage
            .load_account_metadata(account_id, incarnation)
            .await?
            .ok_or_else(recipient_unavailable)?;
        Ok(match request {
            RuntimeRequest::RecipientKeyScope { .. } => RuntimeResponse::RecipientKeyScope {
                scope: current_scope,
            },
            RuntimeRequest::OwnKeyFingerprint { .. } => {
                let keys = &session.keys;
                let envelope: EncryptedData = serde_json::from_str(&keys.encrypted_private_key)
                    .map_err(|_| recipient_unavailable())?;
                let private = Zeroizing::new(
                    decrypt(&envelope, &*keys.master_unlock_key)
                        .map_err(|_| recipient_unavailable())?,
                );
                let public =
                    rsa_public_key_from_private(&private).map_err(|_| recipient_unavailable())?;
                RuntimeResponse::OwnKeyFingerprint {
                    user_id: metadata.user_id,
                    fingerprint: rsa_public_key_fingerprint(&public)
                        .map_err(|_| recipient_unavailable())?,
                }
            }
            RuntimeRequest::VerifyRecipientKey {
                recipient_user_id,
                public_key,
                expected_fingerprint,
                ..
            } => {
                if expected_fingerprint.len() > 256 {
                    return Err(RuntimeError::new(
                        RuntimeErrorCode::RecipientFingerprintMismatch,
                        "Recipient fingerprint is invalid",
                    ));
                }
                let mut verified = self
                    .platform_storage
                    .load_verified_recipient_keys(&metadata)
                    .await?;
                verified.verify(&recipient_user_id, &public_key, &expected_fingerprint)?;
                self.platform_storage
                    .store_verified_recipient_keys(&verified)
                    .await?;
                RuntimeResponse::RecipientKeyVerified
            }
            RuntimeRequest::VerifiedRecipientKey {
                recipient_user_id,
                public_key,
                ..
            } => {
                let verified = self
                    .platform_storage
                    .load_verified_recipient_keys(&metadata)
                    .await?;
                RuntimeResponse::VerifiedRecipientKey {
                    public_key: verified.approved_key(&recipient_user_id, public_key)?,
                }
            }
            _ => unreachable!("only recipient requests enter this module"),
        })
    }
}

fn recipient_unavailable() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthenticationRequired,
        "Recipient verification requires the unlocked Account",
    )
}
