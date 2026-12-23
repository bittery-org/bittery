#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::{
    fs::{File, OpenOptions},
    io::Write,
    path::Path,
};

use serde::Serialize;
use serde_json::{json, Value};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};
use tracing::{info, warn};

use crate::{
    config::AuthConfig, domains::auth::verification_code::VerificationPurpose, error::AppError,
};

impl AuthConfig {
    /// Whether this Server can send mail. The development outbox is the only way so far.
    pub(crate) fn delivers_mail(&self) -> bool {
        self.dev_stubs_enabled
    }
}

/// The single sink every emailed verification code passes through, so a new
/// purpose cannot be added that issues a code and forgets to send it.
pub(crate) fn deliver_code(
    config: &AuthConfig,
    purpose: &VerificationPurpose<'_>,
    email: &str,
    code: &str,
    _delivery_id: &str,
) -> Result<(), AppError> {
    if !config.delivers_mail() {
        return Err(AppError::internal(
			"Auth email delivery is not configured. Set BITTERY_ENABLE_DEV_AUTH_STUBS=true for local development or configure a real email provider.",
		));
    }

    #[cfg(test)]
    emailed_code_capture::record(_delivery_id, code);

    let purpose_slug = purpose.slug();
    info!(%email, %code, purpose = purpose_slug, "[auth-email] Verification code");
    append_to_dev_outbox(
        config.dev_mail_outbox.as_deref(),
        purpose_slug,
        email,
        Some(code),
        purpose_context(purpose),
    );

    Ok(())
}

/// Tells the old address that it no longer belongs to the Account. Whoever reads it may not be the
/// person who changed it, so it does not name the new one.
pub(crate) fn deliver_email_changed_notice(config: &AuthConfig, old_email: &str) {
    if !config.delivers_mail() {
        return;
    }
    info!(email = %old_email, "[auth-email] The email address of the account was changed");
    append_to_dev_outbox(
        config.dev_mail_outbox.as_deref(),
        "email_changed_notice",
        old_email,
        None,
        json!({}),
    );
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DevOutboxEntry<'a> {
    purpose: &'a str,
    email: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<&'a str>,
    context: Value,
    issued_at: String,
}

/// An env-var opt-in behind the already-open dev stub gate keeps plaintext codes off
/// every network surface; an endpoint serving them would be a takeover primitive.
fn append_to_dev_outbox(
    path: Option<&Path>,
    purpose: &str,
    email: &str,
    code: Option<&str>,
    context: Value,
) {
    let Some(path) = path else {
        return;
    };
    let Ok(issued_at) = OffsetDateTime::now_utc().format(&Rfc3339) else {
        return;
    };
    let entry = DevOutboxEntry {
        purpose,
        email,
        code,
        context,
        issued_at,
    };
    let Ok(line) = serde_json::to_string(&entry) else {
        return;
    };

    let mut options = OpenOptions::new();
    options.create(true).append(true);
    // The file holds plaintext codes, so no other account on the box may read it.
    #[cfg(unix)]
    options.mode(0o600);
    let write = options.open(path).and_then(|mut file| {
        restrict_to_owner(&file)?;
        // One `writeln!` per record: a tailing reader must never see a torn line.
        writeln!(file, "{line}")
    });
    if let Err(error) = write {
        warn!(error = %error, path = %path.display(), "[auth-email] Failed to append to dev mail outbox");
    }
}

/// `OpenOptions::mode` only covers a file this call creates, so an outbox left behind
/// with looser bits would hand every local account the plaintext codes. Tighten the
/// open handle, and let a failure abort the append rather than leak.
#[cfg(unix)]
fn restrict_to_owner(file: &File) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;

    let mut permissions = file.metadata()?.permissions();
    if permissions.mode() & 0o077 == 0 {
        return Ok(());
    }
    permissions.set_mode(0o600);
    file.set_permissions(permissions)
}

#[cfg(not(unix))]
fn restrict_to_owner(_file: &File) -> std::io::Result<()> {
    Ok(())
}

fn purpose_context(purpose: &VerificationPurpose<'_>) -> Value {
    match purpose {
        VerificationPurpose::Recovery | VerificationPurpose::EmailChange { .. } => json!({}),
        VerificationPurpose::ShareEmail { share_link_id } => {
            json!({ "shareLinkId": share_link_id })
        }
    }
}

/// Codes are persisted as digests, so a test can only act as the recipient by
/// capturing the plaintext on its way out. The production-generated delivery ID
/// scopes each entry to one verification row, including across parallel test databases.
#[cfg(test)]
pub(crate) mod emailed_code_capture {
    use std::{
        collections::HashMap,
        sync::{Mutex, OnceLock},
    };

    fn store() -> &'static Mutex<HashMap<String, String>> {
        static STORE: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
        STORE.get_or_init(|| Mutex::new(HashMap::new()))
    }

    pub(crate) fn record(delivery_id: &str, code: &str) {
        store()
            .lock()
            .expect("emailed code capture should not be poisoned")
            .insert(delivery_id.to_string(), code.to_string());
    }

    pub(crate) fn latest(delivery_id: &str) -> Option<String> {
        store()
            .lock()
            .expect("emailed code capture should not be poisoned")
            .get(delivery_id)
            .cloned()
    }
}

#[cfg(test)]
#[path = "email_tests.rs"]
mod tests;
