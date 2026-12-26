//! The text on an Emergency Kit that a camera or a file gives back.
//!
//! It says what is printed there anyway: the Server, the email address and the keys. It is no web
//! address, so that no phone sends the keys to anybody when somebody scans it with another app.
use crate::protocol::EmergencyKit;
use bittery_crypto_core::{normalize_email, validate_recovery_key, validate_secret_key};
use url::Url;
use zeroize::Zeroizing;

const KIT: &str = "bittery:emergency-kit";
const VERSION: &str = "1";
/// Far more than a kit needs, and still one QR code.
const MAX_BYTES: usize = 2_048;

/// `None` when this is no kit.
pub(crate) fn write(kit: &EmergencyKit) -> Option<Zeroizing<String>> {
    if !is_valid(kit) {
        return None;
    }
    let mut text = Url::parse(KIT).ok()?;
    {
        let mut fields = text.query_pairs_mut();
        fields.append_pair("v", VERSION);
        fields.append_pair("server", &kit.server_url);
        fields.append_pair("email", &kit.email);
        for (name, key) in [
            ("secretKey", &kit.secret_key),
            ("recoveryKey", &kit.recovery_key),
        ] {
            if let Some(key) = key {
                fields.append_pair(name, key);
            }
        }
    }
    let text = Zeroizing::new(String::from(text));
    (text.len() <= MAX_BYTES).then_some(text)
}

/// `None` for anything that `write` did not make. It is only what somebody holds before a camera, so
/// the page shows the Server and the address, and nothing is sent before the person goes on.
pub(crate) fn read(text: &str) -> Option<EmergencyKit> {
    let text = text.trim();
    if text.len() > MAX_BYTES {
        return None;
    }
    let text = Url::parse(text).ok()?;
    let fields: Vec<_> = text.query_pairs().collect();
    let field = |name: &str| {
        let mut values = fields.iter().filter(|(field, _)| field == name);
        let value = values.next().map(|(_, value)| value.to_string());
        value.filter(|_| values.next().is_none())
    };
    let is_kit = format!("{}:{}", text.scheme(), text.path()) == KIT;
    if !is_kit || field("v")? != VERSION {
        return None;
    }
    let kit = EmergencyKit {
        server_url: field("server")?,
        email: field("email")?,
        secret_key: field("secretKey").map(Into::into),
        recovery_key: field("recoveryKey").map(Into::into),
    };
    is_valid(&kit).then_some(kit)
}

fn is_valid(kit: &EmergencyKit) -> bool {
    let is_server = Url::parse(&kit.server_url).is_ok_and(|url| {
        matches!(url.scheme(), "https" | "http")
            && url.host().is_some()
            && url.username().is_empty()
            && url.password().is_none()
    });
    let is_visible = |text: &str| !text.is_empty() && !text.chars().any(char::is_control);
    let has_secret_key = kit.secret_key.as_deref().map(validate_secret_key);
    let has_recovery_key = kit.recovery_key.as_deref().map(validate_recovery_key);
    is_server
        && is_visible(&kit.email)
        && normalize_email(&kit.email) == kit.email
        && has_secret_key != Some(false)
        && has_recovery_key != Some(false)
        && (has_secret_key.is_some() || has_recovery_key.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET_KEY: &str = "A3-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2";
    const RECOVERY_KEY: &str = "R1-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2-ABCDE-FGHIJ";

    fn kit(secret_key: Option<&str>, recovery_key: Option<&str>) -> EmergencyKit {
        EmergencyKit {
            server_url: "https://vault.example.test:8443/bittery".into(),
            email: "jörg+kit&co@example.test".into(),
            secret_key: secret_key.map(Into::into),
            recovery_key: recovery_key.map(Into::into),
        }
    }

    #[test]
    fn a_kit_can_be_read_back_with_one_key_or_both() {
        for (secret_key, recovery_key) in [
            (Some(SECRET_KEY), Some(RECOVERY_KEY)),
            (Some(SECRET_KEY), None),
            (None, Some(RECOVERY_KEY)),
        ] {
            let kit = kit(secret_key, recovery_key);
            let text = write(&kit).unwrap();
            assert!(!text.starts_with("http"));
            assert_eq!(read(&format!("\n {} ", *text)).as_ref(), Some(&kit));
            assert!(!format!("{kit:?}").contains("ABCDEF"));
        }
    }

    /// Every client writes and reads the same text, so it must not change by accident.
    #[test]
    fn the_text_stays_the_same() {
        let kit = EmergencyKit {
            server_url: "https://vault.example.test".into(),
            email: "user-1@example.com".into(),
            ..kit(Some(SECRET_KEY), Some(RECOVERY_KEY))
        };
        let expected = format!(
            "bittery:emergency-kit?v=1&server=https%3A%2F%2Fvault.example.test\
             &email=user-1%40example.com&secretKey={SECRET_KEY}&recoveryKey={RECOVERY_KEY}"
        );
        assert_eq!(*write(&kit).unwrap(), expected);
    }

    #[test]
    fn anything_else_is_no_kit() {
        let good = write(&kit(Some(SECRET_KEY), None)).unwrap();
        for wrong in [
            String::new(),
            "https://vault.example.test".into(),
            good.replace("bittery:", "https://"),
            good.replace("emergency-kit", "something"),
            good.replace("v=1", "v=2"),
            good.replace("A3-", "B3-"),
            good.replace("secretKey=", "recoveryKey="),
            good.replace("https%3A", "javascript%3A"),
            good.replace("https%3A%2F%2F", "https%3A%2F%2Fsomebody%40"),
            format!("{}&email=other%40example.test", *good),
            good.split("&secretKey").next().unwrap().to_owned(),
            format!("{}&x={}", *good, "x".repeat(MAX_BYTES)),
        ] {
            assert!(read(&wrong).is_none(), "{wrong}");
        }
        assert!(write(&kit(None, None)).is_none());
        assert!(write(&kit(Some("A3-TYPO"), None)).is_none());
    }
}
