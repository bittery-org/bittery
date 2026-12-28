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
use utoipa::ToSchema;

use crate::{
    config::Config,
    domains::auth::verification_code::VerificationPurpose,
    integrations::smtp::{self, Mail, MailProblem},
    shared::language::Language,
};

/// The single sink every emailed verification code passes through, so a new
/// purpose cannot be added that issues a code and forgets to send it.
pub(crate) fn deliver_code(
    config: &Config,
    purpose: &VerificationPurpose<'_>,
    email: &str,
    code: &str,
    _delivery_id: &str,
    language: Language,
) {
    #[cfg(test)]
    emailed_code_capture::record(_delivery_id, code);

    let (subject, body) = code_text(purpose, code, language);
    if !deliver(config, purpose.slug(), email, subject, body) && config.auth.dev_stubs_enabled {
        let purpose_slug = purpose.slug();
        info!(%email, %code, purpose = purpose_slug, "[auth-email] Verification code");
        append_to_dev_outbox(
            config.auth.dev_mail_outbox.as_deref(),
            purpose_slug,
            email,
            Some(code),
            purpose_context(purpose),
        );
    }
}

/// Tells the old address that it no longer belongs to the Account. Whoever reads it may not be the
/// person who changed it, so it does not name the new one.
pub(crate) fn deliver_email_changed_notice(config: &Config, old_email: &str, language: Language) {
    const KIND: &str = "email_changed_notice";
    let (subject, body) = match language {
        Language::En => (
            "Your Bittery email address was changed",
            "This address no longer belongs to your Bittery account. The account now uses another one.\n\nIf that was not you, contact whoever runs your Bittery server.\n",
        ),
        Language::De => (
            "Deine E-Mail-Adresse bei Bittery wurde geändert",
            "Diese Adresse gehört nicht mehr zu deinem Bittery-Konto. Das Konto nutzt jetzt eine andere.\n\nWarst du das nicht? Dann wende dich an die Person, die euren Bittery-Server betreibt.\n",
        ),
    };
    deliver_notice(config, KIND, old_email, subject, body);
}

#[derive(Clone, Copy)]
pub(crate) enum NewCredential {
    MasterPassword,
    SecretKey,
    RecoveryKey,
}

/// Whoever made the new one may not be the person.
pub(crate) fn deliver_new_credential_notice(
    config: &Config,
    email: &str,
    new: NewCredential,
    language: Language,
) {
    let kind = match new {
        NewCredential::MasterPassword => "password_changed_notice",
        NewCredential::SecretKey => "secret_key_changed_notice",
        NewCredential::RecoveryKey => "recovery_key_changed_notice",
    };
    let (subject, what_follows) = match (language, new) {
        (Language::En, NewCredential::MasterPassword) => (
            "The master password of your Bittery account was changed",
            "Your account now has a new master password, and all your devices are signed out. The Recovery Key on your Emergency Kit no longer works.",
        ),
        (Language::En, NewCredential::SecretKey) => (
            "Your Bittery account has a new Secret Key",
            "Your old Emergency Kit no longer works, and all your other devices are signed out.",
        ),
        (Language::En, NewCredential::RecoveryKey) => (
            "Your Bittery account has a new Recovery Key",
            "If you had a Recovery Key before, it no longer works. Keep the new Emergency Kit.",
        ),
        (Language::De, NewCredential::MasterPassword) => (
            "Das Master-Passwort deines Bittery-Kontos wurde geändert",
            "Dein Konto hat jetzt ein neues Master-Passwort, und alle deine Geräte sind abgemeldet. Der Recovery Key auf deinem Notfall-Kit gilt nicht mehr.",
        ),
        (Language::De, NewCredential::SecretKey) => (
            "Dein Bittery-Konto hat einen neuen Secret Key",
            "Dein altes Notfall-Kit gilt nicht mehr, und alle deine anderen Geräte sind abgemeldet.",
        ),
        (Language::De, NewCredential::RecoveryKey) => (
            "Dein Bittery-Konto hat einen neuen Recovery Key",
            "Hattest du schon einen Recovery Key, gilt er nicht mehr. Bewahre das neue Notfall-Kit auf.",
        ),
    };
    let if_not_you = match language {
        Language::En => {
            "If that was not you, contact whoever runs your Bittery server at once."
        }
        Language::De => {
            "Warst du das nicht? Dann wende dich sofort an die Person, die euren Bittery-Server betreibt."
        }
    };
    let body = format!("{what_follows}\n\n{if_not_you}\n");
    deliver_notice(config, kind, email, subject, &body);
}

/// Tells the person that somebody got into the Account with the Recovery Key.
pub(crate) fn deliver_recovered_notice(config: &Config, email: &str, language: Language) {
    const KIND: &str = "account_recovered_notice";
    let (subject, body) = match language {
        Language::En => (
            "Your Bittery account was recovered",
            "Somebody used your Recovery Key and set a new master password. Your old Emergency Kit no longer works, and all your devices are signed out.\n\nIf that was not you, contact whoever runs your Bittery server at once.\n",
        ),
        Language::De => (
            "Dein Bittery-Konto wurde wiederhergestellt",
            "Jemand hat mit deinem Recovery Key ein neues Master-Passwort gesetzt. Dein altes Notfall-Kit gilt nicht mehr, und alle deine Geräte sind abgemeldet.\n\nWarst du das nicht? Dann wende dich sofort an die Person, die euren Bittery-Server betreibt.\n",
        ),
    };
    deliver_notice(config, KIND, email, subject, body);
}

fn deliver_notice(
    config: &Config,
    kind: &'static str,
    to: &str,
    subject: &'static str,
    body: &str,
) {
    if !deliver(config, kind, to, subject, body.to_owned()) && config.auth.dev_stubs_enabled {
        info!(email = %to, kind, "[auth-email] Notice");
        let outbox = config.auth.dev_mail_outbox.as_deref();
        append_to_dev_outbox(outbox, kind, to, None, json!({}));
    }
}

/// How a test mail went.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) enum TestMailOutcome {
    Sent,
    NotSetUp,
    Unreachable,
    NoTls,
    SignInRefused,
    Refused,
    Other,
}

/// Waits for the mail server, because the admin wants to know what it says.
pub(crate) async fn deliver_test_mail(
    config: &Config,
    to: String,
    language: Language,
) -> TestMailOutcome {
    let Some(smtp) = &config.smtp else {
        if !config.auth.dev_stubs_enabled {
            return TestMailOutcome::NotSetUp;
        }
        let outbox = config.auth.dev_mail_outbox.as_deref();
        append_to_dev_outbox(outbox, "test_mail", &to, None, json!({}));
        return TestMailOutcome::Sent;
    };
    let (subject, body) = match language {
        Language::En => (
            "Test email from Bittery",
            "Your Bittery server can send email.\n",
        ),
        Language::De => (
            "Test-E-Mail von Bittery",
            "Dein Bittery-Server kann E-Mails verschicken.\n",
        ),
    };
    let body = body.to_owned();
    let Err(error) = smtp::send(smtp, &Mail { to, subject, body }).await else {
        return TestMailOutcome::Sent;
    };
    warn!(problem = ?error.problem, detail = %error.detail, "The test mail could not be sent");
    match error.problem {
        MailProblem::Unreachable => TestMailOutcome::Unreachable,
        MailProblem::NoTls => TestMailOutcome::NoTls,
        MailProblem::SignInRefused => TestMailOutcome::SignInRefused,
        MailProblem::Refused => TestMailOutcome::Refused,
        MailProblem::Other => TestMailOutcome::Other,
    }
}

/// Hands a mail to the mail server in the background, or answers that there is none.
fn deliver(
    config: &Config,
    kind: &'static str,
    to: &str,
    subject: &'static str,
    body: String,
) -> bool {
    let Some(smtp) = &config.smtp else {
        return false;
    };
    let mail = Mail {
        to: to.to_owned(),
        subject,
        body,
    };
    smtp::send_in_background(smtp.clone(), kind, mail);
    true
}

fn code_text(
    purpose: &VerificationPurpose<'_>,
    code: &str,
    language: Language,
) -> (&'static str, String) {
    let (subject, reason) = match (language, purpose) {
        (Language::En, VerificationPurpose::Recovery) => (
            "Your code to recover your Bittery account",
            "Enter this code in Bittery to recover your account:",
        ),
        (Language::En, VerificationPurpose::ShareEmail { .. }) => (
            "Your code to open a Bittery share link",
            "Enter this code to open what was shared with you:",
        ),
        (Language::En, VerificationPurpose::EmailChange { .. }) => (
            "Your code to confirm your new email address",
            "Enter this code in Bittery to use this address for your account:",
        ),
        (Language::De, VerificationPurpose::Recovery) => (
            "Dein Code, um dein Bittery-Konto wiederherzustellen",
            "Gib diesen Code in Bittery ein, um dein Konto wiederherzustellen:",
        ),
        (Language::De, VerificationPurpose::ShareEmail { .. }) => (
            "Dein Code für einen Freigabelink von Bittery",
            "Gib diesen Code ein, um zu öffnen, was mit dir geteilt wurde:",
        ),
        (Language::De, VerificationPurpose::EmailChange { .. }) => (
            "Dein Code für deine neue E-Mail-Adresse",
            "Gib diesen Code in Bittery ein, um diese Adresse für dein Konto zu nutzen:",
        ),
    };
    let ending = match language {
        Language::En => "It is valid for 15 minutes. If you did not ask for it, ignore this email.",
        Language::De => {
            "Er gilt 15 Minuten. Hast du ihn nicht angefordert, ignoriere diese E-Mail."
        }
    };
    (subject, format!("{reason}\n\n{code}\n\n{ending}\n"))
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
