use serde::{Deserialize, Serialize};
use std::fmt;

/// A one-time invitation token. Its JSON representation is still a string,
/// while Runtime diagnostics redact the value.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct InvitationToken(crate::SecretString);

impl From<String> for InvitationToken {
    fn from(value: String) -> Self {
        Self(value.into())
    }
}

impl InvitationToken {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Borrow the one-time value only for an explicit presentation handoff.
    /// Native bindings copy it into an opaque, redacted object before the Core
    /// response is dropped; ordinary generated records never carry this value.
    pub fn expose_for_delivery(&self) -> &str {
        self.0.as_ref()
    }
}

impl fmt::Debug for InvitationToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("InvitationToken([redacted])")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InvitationCandidate {
    pub recipient_user_id: String,
    pub public_key: String,
    pub fingerprint: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum InvitationUncertainPhase {
    FirstSend,
    CancelOriginal,
    ReplacementSend,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum InvitationAdminAction {
    Cancel,
    Resend,
}

#[cfg(test)]
mod tests {
    use super::InvitationToken;

    #[test]
    fn one_time_token_keeps_string_wire_shape_without_debug_disclosure() {
        let token = InvitationToken::from("once-only-token".to_owned());
        assert_eq!(
            serde_json::to_string(&token).unwrap(),
            "\"once-only-token\""
        );
        assert!(!format!("{token:?}").contains("once-only-token"));
    }
}
