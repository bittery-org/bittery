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
        let now_ms = self.clock.now_ms()?;
        with_item(session, item_id, |state, item| {
            let code = code_of(state, session, item, now_ms)?;
            Ok(RuntimeResponse::ItemTotp { code: code.into() })
        })
    }

    pub(super) fn item_totp_key(
        &self,
        session: &Session,
        item_id: &str,
    ) -> Result<RuntimeResponse, RuntimeError> {
        with_item(session, item_id, |state, item| {
            with_totp(state, session, item, |totp| {
                Ok(RuntimeResponse::ItemTotpKey {
                    key: totp.key.into(),
                })
            })
        })
    }
}

/// The code of this moment.
pub(super) fn code_of(
    state: &AccountState,
    session: &Session,
    item: &ItemProjection,
    now_ms: u64,
) -> Result<String, RuntimeError> {
    with_totp(state, session, item, |totp| {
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
        let now = now_ms / 1_000;
        bittery_crypto_core::generate_totp_at(totp.key, algorithm, digits, period, now)
            .map_err(|_| no_code())
    })
}

fn with_item(
    session: &Session,
    item_id: &str,
    answer: impl FnOnce(&AccountState, &ItemProjection) -> Result<RuntimeResponse, RuntimeError>,
) -> Result<RuntimeResponse, RuntimeError> {
    let shown = session.shown();
    let state = shown.state.as_ref().ok_or_else(no_code)?;
    let item = shown.items.iter().find(|item| item.item_id == item_id);
    answer(state, item.ok_or_else(no_code)?)
}

fn with_totp<T>(
    state: &AccountState,
    session: &Session,
    item: &ItemProjection,
    answer: impl FnOnce(TotpSettings<'_>) -> Result<T, RuntimeError>,
) -> Result<T, RuntimeError> {
    let mut content = open_whole(state, session, item)?;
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
