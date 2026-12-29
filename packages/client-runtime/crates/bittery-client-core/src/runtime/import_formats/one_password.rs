//! 1PUX. Standard and user-defined fields share the same representation. Only consume
//! a field once, keeping the remaining ones (especially concealed ones) on the Item.
use super::*;
use archive::Files;
use std::collections::HashSet;
use time::OffsetDateTime;
use CustomFieldKind::*;

fn first<'a>(values: &[&'a Value]) -> &'a str {
    values
        .iter()
        .map(|v| string(v).trim())
        .find(|s| !s.is_empty())
        .unwrap_or_default()
}
fn key(s: &str) -> String {
    s.chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_lowercase()
}
fn has(value: &str, tokens: &[&str]) -> bool {
    tokens.iter().any(|token| value.contains(token))
}

pub(super) fn read(bytes: &[u8], out: &mut Preview) -> Parsed<()> {
    let (mut tables, files) = archive::with_files(bytes)?;
    let path = tables
        .keys()
        .filter(|n| !n.starts_with("files/") && !n.contains("/files/"))
        .filter_map(|n| {
            let name = n.rsplit('/').next()?.to_ascii_lowercase();
            let rank = if name == "export.data" {
                0
            } else if name.ends_with(".data") {
                1
            } else if name.ends_with(".json") {
                2
            } else {
                return None;
            };
            Some((rank, n.clone()))
        })
        .min()
        .ok_or(Error::MissingExportData)?
        .1;
    let payload = tables.remove(&path).ok_or(Error::MissingExportData)?;
    let root: Value = serde_json::from_slice(&payload).map_err(|_| Error::InvalidExportDataJson)?;
    let prefix = path
        .rsplit_once('/')
        .map(|(dir, _)| format!("{dir}/"))
        .unwrap_or_default();
    let mut archive = Export {
        files,
        prefix,
        remaining: archive::FILE_BUDGET,
    };
    for (a, account) in list(&root["accounts"]).iter().enumerate() {
        let attrs = &account["attrs"];
        let name = present(first(&[
            &attrs["name"],
            &attrs["accountName"],
            &account["name"],
        ]))
        .unwrap_or_else(|| format!("Account {}", a + 1));
        for (i, v) in list(&account["vaults"]).iter().enumerate() {
            archive.vault(
                out,
                v,
                format!("{}-{}", a + 1, i + 1),
                format!("{name} Vault {}", i + 1),
            )?;
        }
    }
    if out.vaults.is_empty() {
        for (i, v) in list(&root["vaults"]).iter().enumerate() {
            archive.vault(
                out,
                v,
                format!("vault-{}", i + 1),
                format!("Imported Vault {}", i + 1),
            )?;
        }
    }
    if out.vaults.is_empty() {
        let v = out.vault(
            root["vaultId"].as_str().unwrap_or("vault-1"),
            root["vaultName"].as_str().unwrap_or("Imported Vault"),
            None,
        );
        archive.items(
            out,
            v,
            if root.is_array() {
                list(&root)
            } else {
                list(&root["items"])
            },
        )?;
    }
    Ok(())
}

struct Export {
    remaining: u64,
    files: Files,
    prefix: String,
}
impl Export {
    fn vault(&mut self, out: &mut Preview, v: &Value, id: String, name: String) -> Parsed<()> {
        // The source UUID can recur across accounts. The account and Vault
        // positions supplied by the caller are unique within this export.
        let name = present(first(&[&v["attrs"]["name"], &v["name"]])).unwrap_or(name);
        let vault = out.vault(&id, &name, None);
        out.spend(0)?;
        self.items(out, vault, list(&v["items"]))
    }

    fn items(&mut self, out: &mut Preview, vault: usize, items: &[Value]) -> Parsed<()> {
        for (index, item) in items.iter().enumerate() {
            out.spend(0)?;
            if !item.is_object() {
                let name = out.vaults[vault].name.clone();
                out.warn(
                    Warning::InvalidItem,
                    [
                        ("itemNumber", &(index + 1).to_string()),
                        ("vaultName", &name),
                    ],
                );
                continue;
            }
            let overview = &item["overview"];
            let d = &item["details"];
            let raw = first(&[
                &item["title"],
                &item["name"],
                &overview["title"],
                &overview["ainfo"],
            ]);
            if string(&item["state"]).eq_ignore_ascii_case("archived") {
                out.warn(Warning::ArchivedSkipped, [("title", raw)]);
                continue;
            }
            if matches!(string(&item["state"]), "trashed" | "deleted") {
                out.warn(Warning::DeletedSkipped, [("title", raw)]);
                continue;
            }
            let title = out.title(vault, index, raw);
            let id = item_id(&item["uuid"])
                .unwrap_or_else(|| format!("{}-item-{}", out.vaults[vault].id, index + 1));
            let source = first(&[
                &item["categoryUuid"],
                &item["category"],
                &item["templateUuid"],
                &item["typeName"],
                &item["type"],
                &overview["subtitle"],
            ]);
            let kind = key(source);
            let mut fields = Fields::collect(item, out, &title);
            let document = kind == "006"
                || has(&kind, &["document", "attachment", "file"])
                || (fields.0.is_empty()
                    && overview["url"].is_null()
                    && (item["file"].is_object() || d["file"].is_object()));
            let files_before = out.vaults[vault].files.len();
            let mut missing = Vec::new();
            let linked = list(&d["sections"])
                .iter()
                .flat_map(|s| list(&s["fields"]))
                .map(|f| &f["value"]["file"]);
            let pointers = [
                &d["files"],
                &d["attachments"],
                &item["files"],
                &item["attachments"],
            ]
            .into_iter()
            .flat_map(list)
            .chain(linked)
            .chain([
                &d["file"],
                &item["file"],
                &d["documentAttributes"],
                &item["documentAttributes"],
            ]);
            let mut seen = HashSet::new();
            for pointer in pointers.filter(|p| p.is_object()) {
                let name = first(&[
                    &pointer["fileName"],
                    &pointer["name"],
                    &pointer["attrs"]["name"],
                ]);
                let doc = first(&[&pointer["documentId"], &pointer["documentID"]]);
                if !seen.insert((doc, name)) {
                    continue;
                }
                let path = format!("{}files/{doc}___{name}", self.prefix);
                if let Some(data) = self
                    .files
                    .get(&path)
                    .filter(|_| !doc.is_empty() && !name.is_empty())
                {
                    // A stored member can belong to several documents. Each upload
                    // counts against the expanded-file budget.
                    let ImportFileSource::Archive { size, .. } = data else {
                        return Err(Error::ImportDamaged.into());
                    };
                    let Some(remaining) = self.remaining.checked_sub(u64::from(*size)) else {
                        missing.push(name);
                        continue;
                    };
                    self.remaining = remaining;
                    out.attach(vault, name, "application/octet-stream", data.clone());
                } else {
                    missing.push(name);
                }
            }
            if document && out.vaults[vault].files.len() == files_before {
                out.warn(Warning::DocumentsSkipped, [("title", &title)]);
                continue;
            }
            if !missing.is_empty() {
                out.warn(
                    Warning::AttachmentsSkipped,
                    [("title", &title), ("files", &missing.join(", "))],
                );
            }
            let category = match kind.as_str() {
                "001" | "005" | "111" => ItemCategory::Login,
                "002" => ItemCategory::CreditCard,
                "003" | "101" => ItemCategory::SecureNote,
                "004" => ItemCategory::Identity,
                _ if document => ItemCategory::SecureNote,
                _ if has(&kind, &["otp", "onetimepassword"]) => ItemCategory::Authenticator,
                _ if has(&kind, &["card", "credit", "payment"]) => ItemCategory::CreditCard,
                _ if has(&kind, &["identity", "passport", "license", "person"]) => {
                    ItemCategory::Identity
                }
                _ if kind.contains("note") => ItemCategory::SecureNote,
                _ if has(&kind, &["login", "password", "website", "server"]) => ItemCategory::Login,
                _ if fields.0.iter().any(Field::otp) => ItemCategory::Authenticator,
                _ => {
                    out.warn(
                        Warning::CategoryFallback,
                        [("title", &title), ("sourceCategory", source)],
                    );
                    ItemCategory::Login
                }
            };
            let mut login = LoginItemData {
                title,
                ..Default::default()
            };
            if matches!(category, ItemCategory::Login | ItemCategory::Authenticator) {
                let code = fields.take_if(|f| {
                    f.otp()
                        && (crate::runtime::item_form::totp_key(&f.value).is_some()
                            || crate::runtime::totp_link::read(&f.value).is_some())
                });
                let code = code.as_deref().unwrap_or_else(|| {
                    first(&[&d["totp"], &d["otp"], &item["totp"], &item["otp"]])
                });
                out.code(&mut login, code, &id);
            }
            if fields.0.iter().any(Field::otp) {
                out.warn(Warning::TotpKeptInField, [("title", &login.title)]);
            }
            let tags = list(&overview["tags"])
                .iter()
                .filter_map(|v| present(string(v).trim()))
                .collect::<Vec<_>>();
            let notes = [
                &d["notesPlain"],
                &d["notes"],
                &item["notesPlain"],
                &item["notes"],
            ]
            .into_iter()
            .find_map(|v| filled(string(v)))
            .or_else(|| fields.take(&["notes", "note", "comment", "remarks"]));
            let draft = match category {
                ItemCategory::Login => {
                    let mut urls = vec![];
                    let mut seen = HashSet::new();
                    let mut add = |raw: &str| {
                        if let Some(address) = url(raw) {
                            if seen.insert(address.clone()) {
                                urls.push(address);
                            }
                        }
                    };
                    add(string(&overview["url"]));
                    for u in list(&overview["urls"]) {
                        add(first(&[u, &u["url"], &u["href"]]));
                    }
                    fields.0.retain(|f| {
                        if !f.hidden && f.url() {
                            add(&f.value);
                            false
                        } else {
                            true
                        }
                    });
                    let mut urls = urls.into_iter();
                    login.url = urls.next();
                    login.urls = urls.collect();
                    login.username = fields
                        .take_if(|f| !f.hidden && f.designation == "username")
                        .or_else(|| fields.take(&["username", "user", "login", "email"]));
                    login.password = fields.password();
                    login.notes = notes;
                    login.tags = tags;
                    login.password_history = list(&d["passwordHistory"])
                        .iter()
                        .filter_map(|h| {
                            Some(PasswordHistoryEntry {
                                password: present(string(&h["value"]))?,
                                changed_at: moment(&h["time"]).unwrap_or_default(),
                            })
                        })
                        .collect();
                    login.custom_fields = fields.rest(&id, login.custom_fields);
                    ItemDraft::Login(login)
                }
                ItemCategory::Identity => {
                    ItemDraft::Identity(fields.identity(&id, login.title, notes, tags))
                }
                ItemCategory::CreditCard => {
                    ItemDraft::CreditCard(fields.card(&id, login.title, notes, tags))
                }
                ItemCategory::Authenticator if login.totp_secret.is_some() => {
                    ItemDraft::Authenticator(AuthenticatorItemData {
                        title: login.title,
                        notes,
                        tags,
                        custom_fields: fields.rest(&id, login.custom_fields),
                        totp_secret: login.totp_secret.unwrap_or_default(),
                        totp_issuer: login.totp_issuer,
                        totp_account_name: login.totp_account_name,
                        totp_digits: login.totp_digits,
                        totp_period: login.totp_period,
                        totp_algorithm: login.totp_algorithm,
                        ..Default::default()
                    })
                }
                _ => {
                    if category == ItemCategory::Authenticator {
                        out.warn(Warning::TotpSecretMissing, [("title", &login.title)]);
                    }
                    ItemDraft::SecureNote(SecureNoteItemData {
                        title: login.title,
                        tags,
                        note: notes.unwrap_or_default(),
                        custom_fields: fields.rest(&id, login.custom_fields),
                        ..Default::default()
                    })
                }
            };
            let flag = |v: &Value| {
                v == true
                    || v == 1
                    || matches!(
                        string(v).trim().to_ascii_lowercase().as_str(),
                        "1" | "yes" | "true"
                    )
            };
            let fav = &item["favIndex"];
            let favorite = fav
                .as_i64()
                .or_else(|| string(fav).parse().ok())
                .map(|n| n > 0)
                .unwrap_or_else(|| flag(&item["favorite"]) || flag(&item["fav"]));
            out.add(vault, draft, favorite);
        }
        Ok(())
    }
}

fn moment(v: &Value) -> Option<String> {
    let d = OffsetDateTime::from_unix_timestamp(v.as_i64()?).ok()?;
    Some(format!(
        "{}T{:02}:{:02}:{:02}.000Z",
        d.date(),
        d.hour(),
        d.minute(),
        d.second()
    ))
}

fn scalar(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => present(s),
        Value::Number(n) => Some(if n.is_f64() {
            n.as_f64()?.to_string()
        } else {
            n.to_string()
        }),
        Value::Bool(b) => Some(b.to_string()),
        Value::Object(obj) => {
            if let Some(m) = v["monthYear"].as_i64() {
                return Some(format!("{:02}/{}", m % 100, m / 100));
            }
            if let Some(date) = moment(&v["date"]) {
                return Some(date.split('T').next()?.into());
            }
            if v["address"].is_object() {
                return present(
                    &["street", "zip", "city", "state", "country"]
                        .iter()
                        .filter_map(|k| filled(string(&v["address"][k])))
                        .collect::<Vec<_>>()
                        .join(", "),
                );
            }
            let preferred = [
                "concealed",
                "value",
                "text",
                "string",
                "url",
                "email",
                "number",
                "phone",
                "address",
                "secret",
                "totp",
                "otp",
                "t",
            ];
            preferred
                .iter()
                .filter_map(|k| obj.get(*k))
                .chain(
                    obj.iter()
                        .filter(|(k, _)| !preferred.contains(&k.as_str()))
                        .map(|(_, v)| v),
                )
                .find_map(scalar)
        }
        _ => None,
    }
}

struct Field {
    label: String,
    search: String,
    designation: String,
    kind: String,
    value: String,
    own: bool,
    hidden: bool,
    address: Option<Address>,
}
impl Field {
    fn parse(f: &Value, own: bool) -> Option<Self> {
        let v = &f["value"];
        if v.get("file").is_some() {
            return None;
        }
        let value = ["value", "v", "text", "string", "data", "concealed"]
            .iter()
            .find_map(|k| scalar(&f[k]))?;
        let mut label = first(&[&f["title"], &f["name"], &f["id"], &f["designation"]]);
        if let Some((prefix, rest)) = label.split_once(':') {
            let prefix = prefix.to_ascii_lowercase();
            if ["section_", "saved on ", "gespeichert auf "]
                .iter()
                .any(|p| prefix.starts_with(p))
            {
                label = rest.trim();
            }
        }
        let designation = key(string(&f["designation"]));
        let kind = key(first(&[&f["type"], &f["fieldType"]]));
        let search = format!(
            "{} {} {designation} {kind}",
            key(first(&[&f["id"], &f["designation"], &f["name"]])),
            key(label)
        );
        // Explicit password fields can have form names like user[password].
        let hidden = designation == "password"
            || kind == "p"
            || f.get("concealed").is_some()
            || ["concealed", "totp", "sshKey"]
                .iter()
                .any(|k| v.get(*k).is_some());
        let address = v["address"].as_object().map(|_| {
            let get = |k: &str| string(&v["address"][k]).to_owned();
            Address {
                id: String::new(),
                street: get("street"),
                city: get("city"),
                state: get("state"),
                country: get("country"),
                zip: get("zip"),
            }
        });
        Some(Self {
            label: present(label).unwrap_or_else(|| "Field".into()),
            search,
            designation,
            kind,
            value,
            hidden,
            own,
            address,
        })
    }
    fn explicit_password(&self) -> bool {
        self.designation == "password" || self.kind == "p"
    }
    fn otp(&self) -> bool {
        if self.explicit_password() {
            return false;
        }
        self.value
            .trim()
            .to_ascii_lowercase()
            .starts_with("otpauth://")
            || has(
                &self.search,
                &[
                    "otp",
                    "onetimepassword",
                    "verificationcode",
                    "authenticator",
                ],
            )
    }
    fn password(&self) -> bool {
        self.explicit_password() || (!self.otp() && has(&self.search, &["password", "passcode"]))
    }
    fn url(&self) -> bool {
        self.kind == "u" || has(&self.search, &["url", "website", "link", "homepage"])
    }
    fn email(&self) -> bool {
        self.kind == "e" || self.search.contains("email")
    }
    fn confirmation(&self) -> bool {
        has(
            &self.search,
            &["repeat", "confirm", "again", "retype", "verify"],
        )
    }
    fn flag(&self) -> bool {
        let s = self.value.trim().to_ascii_lowercase();
        matches!(s.as_str(), "true" | "false" | "yes" | "no" | "on" | "off")
            || (s.len() <= 2 && s.bytes().all(|b| b.is_ascii_digit()))
    }
}

fn contains_private_key(value: &Value) -> bool {
    match value {
        Value::Object(object) => object.iter().any(|(name, member)| {
            matches!(key(name).as_str(), "sshkey" | "privatekey") || contains_private_key(member)
        }),
        Value::Array(values) => values.iter().any(contains_private_key),
        _ => false,
    }
}

struct Fields(Vec<Field>);
impl Fields {
    fn collect(item: &Value, out: &mut Preview, title: &str) -> Self {
        let d = &item["details"];
        // A private key cannot be represented by a hidden text field. Even a
        // concealed field would send its contents to the host in the preview.
        let mut skipped = false;
        let mut parse = |f: &Value, own| {
            if contains_private_key(f) || key(string(&f["type"])) == "sshkey" {
                skipped = true;
                None
            } else {
                Field::parse(f, own)
            }
        };
        let mut fields: Vec<_> = [&item["fields"], &d["fields"], &d["loginFields"]]
            .into_iter()
            .flat_map(list)
            .filter_map(|f| parse(f, false))
            .collect();
        if let Some(f) = parse(
            &serde_json::json!({"designation":"password","value":d["password"]}),
            false,
        ) {
            fields.push(f);
        }
        fields.extend(
            list(&d["sections"])
                .iter()
                .flat_map(|s| list(&s["fields"]))
                .filter_map(|f| parse(f, true)),
        );
        if skipped {
            out.warn(Warning::SshKeysSkipped, [("title", title)]);
        }
        Self(fields)
    }
    fn take_if(&mut self, matches: impl Fn(&Field) -> bool) -> Option<String> {
        let i = self.0.iter().position(matches)?;
        Some(self.0.remove(i).value)
    }
    fn take(&mut self, tokens: &[&str]) -> Option<String> {
        self.take_if(|f| !f.hidden && has(&f.search, tokens))
    }
    fn secret(&mut self, tokens: &[&str]) -> Option<String> {
        self.take_if(|f| has(&f.search, tokens))
    }
    fn password(&mut self) -> Option<String> {
        let (i, _) = self
            .0
            .iter()
            .enumerate()
            .filter(|(_, f)| f.password())
            .min_by_key(|(_, f)| {
                (
                    f.designation != "password",
                    !f.explicit_password(),
                    f.flag(),
                    f.confirmation(),
                    if f.designation == "password" {
                        0
                    } else {
                        usize::MAX - f.value.len()
                    },
                )
            })?;
        let value = self.0.remove(i).value;
        self.0
            .retain(|f| f.own || !f.password() || f.value != value);
        Some(value)
    }
    fn rest(self, id: &str, mut result: Vec<CustomField>) -> Vec<CustomField> {
        for f in self.0 {
            if !f.own && !f.explicit_password() && f.password() && (f.confirmation() || f.flag()) {
                continue;
            }
            let ty = if f.hidden || f.password() || f.otp() {
                Password
            } else if f.email() {
                Email
            } else if f.url() {
                Url
            } else {
                Text
            };
            field(&mut result, id, &f.label, &f.value, ty);
        }
        result
    }
    fn address(&mut self) -> [String; 5] {
        [
            self.take(&["street", "addressline1", "address1"])
                .or_else(|| self.take(&["address"])),
            self.take(&["city", "town"]),
            self.take(&["state", "province", "region"]),
            self.take(&["zip", "postal", "postcode"]),
            self.take(&["country"]),
        ]
        .map(Option::unwrap_or_default)
    }
    fn identity(
        mut self,
        id: &str,
        title: String,
        notes: Option<String>,
        tags: Vec<String>,
    ) -> IdentityItemData {
        let mut data = IdentityItemData {
            title,
            notes,
            tags,
            first_name: self.take(&["firstname", "givenname"]),
            middle_name: self.take(&["middlename"]),
            last_name: self.take(&["lastname", "surname", "familyname"]),
            email: self.take_if(|f| !f.hidden && f.email()),
            date_of_birth: self.take(&["dateofbirth", "birthdate", "dob"]),
            ssn: self.secret(&["ssn", "socialsecurity"]),
            passport_number: self.secret(&["passport"]),
            drivers_license: self.secret(&["driverslicense", "driverlicense", "license"]),
            ..Default::default()
        };
        self.0.retain_mut(|f| {
            if f.hidden {
                return true;
            }
            if let Some(mut address) = f.address.take() {
                address.id = format!("{id}-address-{}", data.addresses.len() + 1);
                data.addresses.push(address);
                return false;
            }
            if f.kind == "tel" || has(&f.search, &["phone", "mobile", "cell", "telephone", "tel"]) {
                data.phone_numbers.push(PhoneNumber {
                    id: format!("{id}-phone-{}", data.phone_numbers.len() + 1),
                    label: f.label.clone(),
                    number: f.value.clone(),
                });
                return false;
            }
            true
        });
        if data.addresses.is_empty() {
            let parts = self.address();
            contact(&mut data, id, "", parts.each_ref().map(String::as_str));
        }
        data.custom_fields = self.rest(id, Vec::new());
        data
    }
    fn card(
        mut self,
        id: &str,
        title: String,
        notes: Option<String>,
        tags: Vec<String>,
    ) -> CreditCardItemData {
        let cardholder_name = self.take(&["cardholder", "nameoncard", "cardname"]);
        let card_number = self.secret(&["cardnumber", "ccnum", "ccnumber"]);
        let cvv = self.secret(&["cvv", "cvc", "securitycode"]);
        let pin = self.take_if(|f| f.search.split_whitespace().any(|s| s == "pin"));
        let expiry_date = self
            .take(&["expiry", "expiration", "expdate", "validuntil"])
            .map(|raw| {
                let s = raw.trim();
                if let Some((year, month)) = s.split_once('-') {
                    return format!("{month}/{year}");
                }
                if matches!(s.len(), 4 | 6) && s.bytes().all(|b| b.is_ascii_digit()) {
                    return format!("{}/{}", &s[..2], &s[2..]);
                }
                s.into()
            });
        let billing_address = self.take(&["billingaddress", "billaddress"]).or_else(|| {
            present(
                &self
                    .address()
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(", "),
            )
        });
        CreditCardItemData {
            title,
            notes,
            tags,
            cardholder_name,
            card_number,
            cvv,
            pin,
            expiry_date,
            billing_address,
            custom_fields: self.rest(id, Vec::new()),
            ..Default::default()
        }
    }
}
