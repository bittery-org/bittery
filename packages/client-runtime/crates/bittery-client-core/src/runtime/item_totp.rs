//! One-time codes. The list only says which Items have them, and the key stays here.
use super::export::open_whole;
use super::*;
use crate::{protocol::TotpSettings, ItemDraft, TotpAlgorithm, TotpDigits};

impl Runtime {
    pub(super) fn item_totp(
        &self,
        session: &Session,
        item_id: &str,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let now = self.clock.now_ms()? / 1_000;
        with_totp(session, item_id, |totp| {
            let algorithm = match totp.algorithm {
                TotpAlgorithm::Sha1 => "SHA1",
                TotpAlgorithm::Sha256 => "SHA256",
                TotpAlgorithm::Sha512 => "SHA512",
            };
            let digits = match totp.digits {
                TotpDigits::Six => 6,
                TotpDigits::Seven => 7,
                TotpDigits::Eight => 8,
            };
            let period = u64::from(totp.period);
            let code =
                bittery_crypto_core::generate_totp_at(totp.key, algorithm, digits, period, now);
            let code = code.map_err(|_| no_code())?;
            Ok(RuntimeResponse::ItemTotp { code: code.into() })
        })
    }

    pub(super) fn item_totp_key(
        &self,
        session: &Session,
        item_id: &str,
    ) -> Result<RuntimeResponse, RuntimeError> {
        with_totp(session, item_id, |totp| {
            Ok(RuntimeResponse::ItemTotpKey {
                key: totp.key.into(),
            })
        })
    }
}

fn with_totp(
    session: &Session,
    item_id: &str,
    answer: impl FnOnce(TotpSettings<'_>) -> Result<RuntimeResponse, RuntimeError>,
) -> Result<RuntimeResponse, RuntimeError> {
    let shown = session.shown();
    let state = shown.state.as_ref().ok_or_else(no_code)?;
    let item = shown.items.iter().find(|item| item.item_id == item_id);
    let mut content = open_whole(state, session, item.ok_or_else(no_code)?)?;
    let answered = content.totp().ok_or_else(no_code).and_then(answer);
    wipe(&mut content);
    answered
}

fn wipe(content: &mut ItemDraft) {
    use zeroize::Zeroize;
    content.zeroize();
}

fn no_code() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::InvariantViolation,
        "this Item makes no one-time codes",
    )
}
