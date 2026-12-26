use sqlx::{query_scalar, PgPool};

use crate::{error::AppError, shared::transaction::database_error};

use super::service::load_team_membership_actor;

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
    let not_found = || AppError::not_found("Team not found");
    let actor = load_team_membership_actor(pool, user_id)
        .await?
        .ok_or_else(not_found)?;
    let team_id = actor.team_id.ok_or_else(not_found)?;

    if !actor.role.can_manage() {
        return Err(AppError::forbidden(
            "Only team owner or admin can access this console",
        ));
    }

    Ok(TeamAdmin { team_id })
}

/// Gate for what concerns the whole Server. Whoever left the Team owns a personal one, and that does
/// not make them run the Server.
pub(crate) async fn authorize_server_admin(pool: &PgPool, user_id: &str) -> Result<(), AppError> {
    let team_id = authorize_team_admin(pool, user_id).await?.team_id;
    let runs_the_server: bool =
        query_scalar("SELECT EXISTS(SELECT 1 FROM team WHERE id = $1 AND type = 'organization')")
            .bind(&team_id)
            .fetch_one(pool)
            .await
            .map_err(|error| database_error(error, "Failed to load the Team of an admin"))?;
    if runs_the_server {
        Ok(())
    } else {
        Err(AppError::forbidden(
            "Only an admin of this server can do this",
        ))
    }
}
