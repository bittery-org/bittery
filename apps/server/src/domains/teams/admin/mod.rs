use sqlx::PgPool;

use crate::error::AppError;

use super::audit::load_actor;

pub(crate) mod access;
pub(crate) mod test_mail;

/// Proof that a caller is the owner/admin of a team.
///
/// Only obtainable through [`authorize_team_admin`], so any handler holding one has
/// already passed the role check.
#[derive(Debug, Clone)]
pub(crate) struct TeamAdmin {
    pub team_id: String,
}

/// Gate for every admin-console query.
///
/// The console exposes one member's footprint to another user, so this is the single
/// place that decides who may look. Keep it that way — callers must not re-derive it.
pub(crate) async fn authorize_team_admin(
    pool: &PgPool,
    user_id: &str,
) -> Result<TeamAdmin, AppError> {
    let actor = load_actor(pool, user_id).await?;
    let team_id = actor
        .team_id
        .clone()
        .ok_or_else(|| AppError::not_found("Team not found"))?;

    if !actor.role.can_manage() {
        return Err(AppError::forbidden(
            "Only team owner or admin can access this console",
        ));
    }

    Ok(TeamAdmin { team_id })
}
