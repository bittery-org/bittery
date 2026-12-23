//! Typed Domain proof versus a transaction that did not reach a decision.
use super::plans::FinalizeError;
use crate::{
    db::enums::{OperationRejectionCode, VaultKeyRotationStaleReason},
    error::AppError,
};

#[derive(Debug)]
pub(crate) enum RotationFailure {
    Rejected {
        code: OperationRejectionCode,
        stale: Option<(String, VaultKeyRotationStaleReason)>,
    },
    Infrastructure(AppError),
}
impl RotationFailure {
    pub(crate) fn rejected(code: OperationRejectionCode) -> Self {
        Self::Rejected { code, stale: None }
    }
    pub(crate) fn finalize(plan_id: &str, error: FinalizeError) -> Self {
        match error {
            FinalizeError::Stale(reason) => Self::Rejected {
                code: OperationRejectionCode::RotationPlanStale,
                stale: Some((plan_id.to_owned(), reason)),
            },
            FinalizeError::InvalidState => {
                Self::rejected(OperationRejectionCode::RotationPlanUnavailable)
            }
            FinalizeError::Incomplete => {
                Self::rejected(OperationRejectionCode::RotationPlanIncomplete)
            }
            FinalizeError::RetryableConflict => AppError::retryable_conflict(
                "Concurrent update interrupted Rotation; retry the request",
            )
            .into(),
            FinalizeError::Database(message) => {
                tracing::error!(%message, "Rotation transaction failed");
                AppError::internal("Rotation transaction failed").into()
            }
        }
    }
}
impl From<AppError> for RotationFailure {
    fn from(value: AppError) -> Self {
        Self::Infrastructure(value)
    }
}
