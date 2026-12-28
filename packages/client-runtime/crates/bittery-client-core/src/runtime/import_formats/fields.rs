use super::*;
use crate::runtime::{item_form::totp_key, totp_link};
use url::Url;

pub(super) fn string(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
pub(super) fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
pub(super) fn filled(value: &str) -> Option<String> {
    (!value.trim().is_empty()).then(|| value.to_owned())
}
pub(super) fn present(value: &str) -> Option<String> {
    (!value.is_empty()).then(|| value.to_owned())
}

/// The ID of an Item in the file. Each of its fields repeats it, so a long one is none.
pub(super) fn item_id(v: &Value) -> Option<String> {
    present(string(v)).filter(|id| id.len() <= 64)
}

pub(super) fn url(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.starts_with("//") {
        return Some(format!("https:{s}"));
    }
    let host = s.split('/').next()?;
    if s.starts_with("www.")
        || (host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            && host.rsplit_once('.').is_some_and(|(start, end)| {
                !start.is_empty() && end.len() >= 2 && end.bytes().all(|b| b.is_ascii_alphabetic())
            }))
    {
        return Some(format!("https://{s}"));
    }
    present(s)
}

pub(super) fn expiry(month: &str, year: &str) -> Option<String> {
    let (month, year) = (month.trim(), year.trim());
    if month.len() > 2
        || !matches!(year.len(), 2 | 4)
        || !month
            .bytes()
            .chain(year.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let month = month.parse::<u8>().ok()?;
    (1..=12).contains(&month).then(|| {
        format!(
            "{month:02}/{}{year}",
            if year.len() == 2 { "20" } else { "" }
        )
    })
}

pub(super) fn login(
    title: String,
    address: &str,
    user: &str,
    password: &str,
    notes: &str,
) -> LoginItemData {
    let url = url(address);
    LoginItemData {
        title,
        urls: url.iter().cloned().collect(),
        url,
        username: filled(user),
        password: present(password),
        notes: present(notes),
        ..Default::default()
    }
}
pub(super) fn note(title: String, body: &str, custom_fields: Vec<CustomField>) -> ItemDraft {
    ItemDraft::SecureNote(SecureNoteItemData {
        title,
        note: body.into(),
        custom_fields,
        ..Default::default()
    })
}
pub(super) fn field(
    fields: &mut Vec<CustomField>,
    id: &str,
    label: &str,
    value: &str,
    field_type: CustomFieldKind,
) {
    fields.push(CustomField {
        id: format!("{id}-custom-{}", fields.len() + 1),
        label: label.to_owned(),
        value: value.to_owned(),
        field_type,
    });
}

impl Preview {
    /// Keep a key even when Bittery cannot make this kind of one-time code.
    pub(super) fn code(&mut self, data: &mut LoginItemData, raw: &str, id: &str) {
        let raw = raw.trim();
        if raw.is_empty() {
            return;
        }
        if let Some(key) = totp_key(raw) {
            data.totp_secret = Some(key);
            return;
        }
        let Some(otp) = totp_link::read(raw) else {
            field(
                &mut data.custom_fields,
                id,
                "TOTP",
                raw,
                CustomFieldKind::Password,
            );
            self.warn(Warning::TotpKeptInField, [("title", &data.title)]);
            return;
        };
        data.totp_secret = Some(otp.secret);
        data.totp_issuer = otp.issuer;
        data.totp_account_name = otp.account_name;
        let mut unsupported = false;
        if let Ok(link) = Url::parse(raw) {
            for (key, value) in link.query_pairs() {
                match key.as_ref() {
                    "algorithm"
                        if matches!(
                            value.to_ascii_uppercase().as_str(),
                            "SHA1" | "SHA256" | "SHA512"
                        ) =>
                    {
                        data.totp_algorithm = Some(otp.algorithm)
                    }
                    "digits" if matches!(value.as_ref(), "6" | "7" | "8") => {
                        data.totp_digits = Some(otp.digits)
                    }
                    "period" if value.parse::<u32>().is_ok_and(|n| n > 0) => {
                        data.totp_period = Some(otp.period)
                    }
                    "encoder" | "digits" | "algorithm" | "period" if !value.trim().is_empty() => {
                        unsupported = true
                    }
                    _ => {}
                }
            }
        }
        if unsupported {
            self.warn(Warning::TotpSettingsUnsupported, [("title", &data.title)]);
        }
    }
}

pub(super) fn contact(data: &mut IdentityItemData, id: &str, phone: &str, parts: [&str; 5]) {
    if let Some(number) = filled(phone) {
        data.phone_numbers.push(PhoneNumber {
            id: format!("{id}-phone-1"),
            label: "Other".into(),
            number,
        });
    }
    if parts.iter().any(|s| !s.trim().is_empty()) {
        let [street, city, state, zip, country] = parts.map(str::to_owned);
        data.addresses.push(Address {
            id: format!("{id}-address-1"),
            street,
            city,
            state,
            zip,
            country,
        });
    }
}
