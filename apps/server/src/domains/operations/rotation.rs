//! Closed retained Rotation answers. The Domain owns policies; this boundary owns retention.
use crate::{
    db::enums::{OperationKind, VaultKeyRotationStaleReason},
    error::AppError,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum InitialRotationPlanState {
    Preparing,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct RotationPlanSnapshot {
    pub id: String,
    pub vault_id: String,
    pub initiator_user_id: String,
    pub expected_key_version: i32,
    pub state: InitialRotationPlanState,
    #[schema(format = DateTime)]
    pub idle_expires_at: String,
    #[schema(format = DateTime)]
    pub absolute_expires_at: String,
}
impl From<crate::domains::vaults::rotation::plans::RotationPlanSummary> for RotationPlanSnapshot {
    fn from(plan: crate::domains::vaults::rotation::plans::RotationPlanSummary) -> Self {
        Self {
            id: plan.id,
            vault_id: plan.vault_id,
            initiator_user_id: plan.initiator_user_id,
            expected_key_version: plan.expected_key_version,
            state: InitialRotationPlanState::Preparing,
            idle_expires_at: plan.idle_expires_at,
            absolute_expires_at: plan.absolute_expires_at,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct RotationStaleDetails {
    pub plan_id: String,
    pub reason: VaultKeyRotationStaleReason,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum CreateVaultMemberRemovalRotationPlansResult {
    Applied {
        plans: Vec<RotationPlanSnapshot>,
    },
    Rejected {
        code: CreateVaultMemberRemovalRotationPlansRejectionCode,
    },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CreateVaultMemberRemovalRotationPlansRejectionCode {
    VaultAccessDenied,
    VaultMemberNotFound,
    SelfRemovalForbidden,
    VaultOwnerProtected,
    VaultAdminPeerProtected,
    SharedVaultRequired,
    VaultSharingEntitlementDenied,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum FinalizeVaultMemberRemovalRotationPlansResult {
    Applied {
        rotations: Vec<crate::domains::vaults::rotation::plans::RotationResult>,
    },
    Rejected {
        code: FinalizeVaultMemberRemovalRotationPlansRejectionCode,
        #[serde(skip_serializing_if = "Option::is_none")]
        details: Option<RotationStaleDetails>,
    },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum FinalizeVaultMemberRemovalRotationPlansRejectionCode {
    VaultAccessDenied,
    VaultMembershipChanged,
    SelfRemovalForbidden,
    VaultOwnerProtected,
    VaultAdminPeerProtected,
    SharedVaultRequired,
    VaultSharingEntitlementDenied,
    RotationPlanUnavailable,
    RotationPlanMismatch,
    RotationPlanIncomplete,
    RotationPlanStale,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum CreateTeamLeaveRotationPlansResult {
    Applied {
        plans: Vec<RotationPlanSnapshot>,
    },
    Rejected {
        code: CreateTeamLeaveRotationPlansRejectionCode,
    },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CreateTeamLeaveRotationPlansRejectionCode {
    TeamMemberNotFound,
    PersonalTeamDepartureForbidden,
    TeamOwnerLeaveForbidden,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum FinalizeTeamLeaveRotationPlansResult {
    Applied {
        rotations: Vec<crate::domains::vaults::rotation::plans::RotationResult>,
        #[serde(rename = "personalTeamId")]
        personal_team_id: String,
    },
    Rejected {
        code: FinalizeTeamLeaveRotationPlansRejectionCode,
        #[serde(skip_serializing_if = "Option::is_none")]
        details: Option<RotationStaleDetails>,
    },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum FinalizeTeamLeaveRotationPlansRejectionCode {
    TeamMembershipChanged,
    PersonalTeamDepartureForbidden,
    TeamOwnerLeaveForbidden,
    RotationPlanUnavailable,
    RotationPlanMismatch,
    RotationPlanIncomplete,
    RotationPlanStale,
    RotationPlanSetMismatch,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum CreateTeamMemberRemovalRotationPlansResult {
    Applied {
        plans: Vec<RotationPlanSnapshot>,
    },
    Rejected {
        code: CreateTeamMemberRemovalRotationPlansRejectionCode,
    },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CreateTeamMemberRemovalRotationPlansRejectionCode {
    TeamMemberNotFound,
    PersonalTeamDepartureForbidden,
    SelfRemovalForbidden,
    TeamManagementDenied,
    TeamOwnerProtected,
    TeamManagementEntitlementDenied,
    VaultManagementIncomplete,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum FinalizeTeamMemberRemovalRotationPlansResult {
    Applied {
        rotations: Vec<crate::domains::vaults::rotation::plans::RotationResult>,
        #[serde(rename = "personalTeamId")]
        personal_team_id: String,
    },
    Rejected {
        code: FinalizeTeamMemberRemovalRotationPlansRejectionCode,
        #[serde(skip_serializing_if = "Option::is_none")]
        details: Option<RotationStaleDetails>,
    },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum FinalizeTeamMemberRemovalRotationPlansRejectionCode {
    TeamMembershipChanged,
    PersonalTeamDepartureForbidden,
    SelfRemovalForbidden,
    TeamManagementDenied,
    TeamOwnerProtected,
    TeamManagementEntitlementDenied,
    VaultManagementIncomplete,
    RotationPlanUnavailable,
    RotationPlanMismatch,
    RotationPlanIncomplete,
    RotationPlanStale,
    RotationPlanSetMismatch,
}

use super::{
    begin_operation, finish_operation, operation_fingerprint, Decision, Operation,
    OperationResolution,
};
use crate::{
    config::DeploymentMode,
    db::{
        enums::BillingPlan,
        events::{
            begin_serializable_sync_event_transaction, generate_resource_id, insert_audit_event,
        },
    },
    domains::{
        billing::sync_team_seats_best_effort,
        vaults::rotation::{
            departure::{self, Intent},
            failure::RotationFailure,
            membership, plans,
        },
    },
    integrations::stripe::BillingGateway,
    shared::transaction::database_error,
};
use sqlx::{query, PgPool, Postgres, Transaction};

/// Route identity is structural: a voluntary request cannot acquire an administrative fingerprint.
pub(crate) enum RotationEffect {
    CreateVaultRemoval {
        vault_id: String,
        target_id: String,
    },
    FinalizeVaultRemoval {
        vault_id: String,
        target_id: String,
        plan_id: String,
    },
    CreateTeamLeave {
        team_id: String,
    },
    FinalizeTeamLeave {
        team_id: String,
        plan_ids: Vec<String>,
    },
    CreateTeamRemoval {
        team_id: String,
        target_id: String,
    },
    FinalizeTeamRemoval {
        team_id: String,
        target_id: String,
        plan_ids: Vec<String>,
    },
}
impl RotationEffect {
    fn kind(&self) -> OperationKind {
        match self {
            Self::CreateVaultRemoval { .. } => OperationKind::CreateVaultMemberRemovalRotationPlans,
            Self::FinalizeVaultRemoval { .. } => {
                OperationKind::FinalizeVaultMemberRemovalRotationPlans
            }
            Self::CreateTeamLeave { .. } => OperationKind::CreateTeamLeaveRotationPlans,
            Self::FinalizeTeamLeave { .. } => OperationKind::FinalizeTeamLeaveRotationPlans,
            Self::CreateTeamRemoval { .. } => OperationKind::CreateTeamMemberRemovalRotationPlans,
            Self::FinalizeTeamRemoval { .. } => {
                OperationKind::FinalizeTeamMemberRemovalRotationPlans
            }
        }
    }
    fn route(&self) -> &'static str {
        match self {
            Self::CreateVaultRemoval { .. } => {
                "POST /api/v1/vaults/{vaultId}/members/{userId}/removal-rotation-plans"
            }
            Self::FinalizeVaultRemoval { .. } => {
                "POST /api/v1/vaults/{vaultId}/members/{userId}/removal-rotation-plans/finalize"
            }
            Self::CreateTeamLeave { .. } => "POST /api/v1/teams/{teamId}/leave-rotation-plans",
            Self::FinalizeTeamLeave { .. } => {
                "POST /api/v1/teams/{teamId}/leave-rotation-plans/finalize"
            }
            Self::CreateTeamRemoval { .. } => {
                "POST /api/v1/teams/{teamId}/members/{userId}/removal-rotation-plans"
            }
            Self::FinalizeTeamRemoval { .. } => {
                "POST /api/v1/teams/{teamId}/members/{userId}/removal-rotation-plans/finalize"
            }
        }
    }
    fn path_values(&self) -> Vec<&str> {
        match self {
            Self::CreateVaultRemoval {
                vault_id,
                target_id,
            }
            | Self::FinalizeVaultRemoval {
                vault_id,
                target_id,
                ..
            } => vec![vault_id, target_id],
            Self::CreateTeamLeave { team_id } | Self::FinalizeTeamLeave { team_id, .. } => {
                vec![team_id]
            }
            Self::CreateTeamRemoval { team_id, target_id }
            | Self::FinalizeTeamRemoval {
                team_id, target_id, ..
            } => vec![team_id, target_id],
        }
    }
    fn billing_team(&self) -> Option<&str> {
        match self {
            Self::FinalizeTeamLeave { team_id, .. } | Self::FinalizeTeamRemoval { team_id, .. } => {
                Some(team_id)
            }
            _ => None,
        }
    }
}
pub(crate) struct RotationOperationInput {
    pub operation_id: String,
    pub user_id: String,
    pub effect: RotationEffect,
    pub raw_body: Vec<u8>,
    pub deployment_mode: DeploymentMode,
}
fn snapshot_payload(plans: Vec<plans::RotationPlanSummary>) -> serde_json::Value {
    serde_json::json!({"plans": plans.into_iter().map(RotationPlanSnapshot::from).collect::<Vec<_>>()})
}
async fn apply(
    tx: &mut Transaction<'_, Postgres>,
    input: &RotationOperationInput,
) -> Result<(serde_json::Value, Option<BillingPlan>), RotationFailure> {
    let actor = &input.user_id;
    let mode = input.deployment_mode;
    match &input.effect {
        RotationEffect::CreateVaultRemoval {
            vault_id,
            target_id,
        } => {
            let plan = membership::create_removal_plan_in_transaction(
                tx, mode, actor, vault_id, target_id,
            )
            .await?;
            Ok((snapshot_payload(vec![plan]), None))
        }
        RotationEffect::FinalizeVaultRemoval {
            vault_id,
            target_id,
            plan_id,
        } => {
            let result = membership::finalize_removal_in_transaction(
                tx, mode, actor, vault_id, target_id, plan_id,
            )
            .await?;
            Ok((serde_json::json!({"rotations":[result.rotation]}), None))
        }
        RotationEffect::CreateTeamLeave { team_id } => {
            let result = departure::create_plans_in_transaction(
                tx,
                mode,
                team_id,
                actor,
                actor,
                Intent::Voluntary,
            )
            .await?;
            Ok((snapshot_payload(result.plans), None))
        }
        RotationEffect::CreateTeamRemoval { team_id, target_id } => {
            let result = departure::create_plans_in_transaction(
                tx,
                mode,
                team_id,
                actor,
                target_id,
                Intent::Administrative,
            )
            .await?;
            Ok((snapshot_payload(result.plans), None))
        }
        RotationEffect::FinalizeTeamLeave { team_id, plan_ids } => {
            let (result, billing) = departure::finalize_in_transaction(
                tx,
                mode,
                team_id,
                actor,
                actor,
                Intent::Voluntary,
                plan_ids,
            )
            .await?;
            Ok((
                serde_json::json!({"rotations":result.rotations,"personalTeamId":result.personal_team_id}),
                Some(billing),
            ))
        }
        RotationEffect::FinalizeTeamRemoval {
            team_id,
            target_id,
            plan_ids,
        } => {
            let (result, billing) = departure::finalize_in_transaction(
                tx,
                mode,
                team_id,
                actor,
                target_id,
                Intent::Administrative,
                plan_ids,
            )
            .await?;
            Ok((
                serde_json::json!({"rotations":result.rotations,"personalTeamId":result.personal_team_id}),
                Some(billing),
            ))
        }
    }
}

/// SERIALIZABLE protects plan snapshots and finalization against concurrent non-Sync policy writers.
/// A waiter can start its snapshot before the winner commits; retrying that transient transaction
/// opens a fresh snapshot and observes the winner's retained answer. No transient attempt is retained.
pub(crate) async fn execute(
    pool: &PgPool,
    billing_gateway: Option<&dyn BillingGateway>,
    input: RotationOperationInput,
) -> Result<OperationResolution, AppError> {
    let mut attempt = 0;
    let (resolution, billing) = loop {
        match execute_attempt(pool, &input).await {
            Err(error)
                if error.code == crate::error::AppErrorCode::RetryableConflict && attempt < 2 =>
            {
                attempt += 1;
            }
            result => break result?,
        }
    };
    if let (Some(team_id), Some(billing)) = (input.effect.billing_team(), billing) {
        sync_team_seats_best_effort(pool, billing_gateway, team_id, billing).await;
    }
    Ok(resolution)
}
async fn execute_attempt(
    pool: &PgPool,
    input: &RotationOperationInput,
) -> Result<(OperationResolution, Option<BillingPlan>), AppError> {
    let transaction = begin_serializable_sync_event_transaction(pool)
        .await
        .map_err(|error| database_error(error, "Failed to begin Rotation Operation"))?;
    let kind = input.effect.kind();
    let operation = Operation {
        id: &input.operation_id,
        user_id: &input.user_id,
        kind,
        fingerprint: operation_fingerprint(
            kind,
            input.effect.route(),
            &input.effect.path_values(),
            &input.raw_body,
            None,
        ),
        client_id: None,
    };
    let mut tx = match begin_operation(transaction, &operation).await? {
        Ok(transaction) => transaction,
        Err(decided) => return Ok((decided, None)),
    };
    let mut billing = None;
    query("SAVEPOINT rotation_effect")
        .execute(&mut *tx)
        .await
        .map_err(|error| database_error(error, "Failed to begin Rotation effects"))?;
    let (decision, audit_action, code) = match apply(&mut tx, input).await {
        Ok((payload, plan)) => {
            billing = plan;
            (
                Decision::Applied(payload),
                "rotation_operation_applied",
                None,
            )
        }
        Err(RotationFailure::Infrastructure(error)) => return Err(error),
        Err(RotationFailure::Rejected { code, stale }) => {
            query("ROLLBACK TO SAVEPOINT rotation_effect")
                .execute(&mut *tx)
                .await
                .map_err(|error| database_error(error, "Failed to roll back Rotation effects"))?;
            let mut details = None;
            if let Some((plan_id, reason)) = stale {
                plans::mark_stale(&mut tx, &plan_id, reason)
                    .await
                    .map_err(|error| {
                        database_error(error, "Failed to retain stale Rotation state")
                    })?;
                details = Some(serde_json::json!({ "planId": plan_id, "reason": reason }));
            }
            (
                Decision::Rejected { code, details },
                "rotation_operation_rejected",
                Some(code),
            )
        }
    };
    insert_audit_event(
        &mut *tx,
        &generate_resource_id("audit"),
        &input.user_id,
        audit_action,
        "operation",
        &input.operation_id,
        Some(serde_json::json!({ "kind": kind, "code": code })),
    )
    .await?;
    let resolution = finish_operation(tx, &operation, decision).await?;
    Ok((resolution, billing))
}
