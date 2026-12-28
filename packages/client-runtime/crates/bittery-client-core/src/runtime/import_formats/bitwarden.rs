use super::*;
use std::collections::HashSet;
use CustomFieldKind::{Password, Text};

fn unfiled(out: &mut Preview) -> usize {
    if out.shared {
        out.vault(
            "bitwarden-no-collection",
            "No Collection",
            Some(ImportVaultName::NoCollection),
        )
    } else {
        out.vault(
            "bitwarden-no-folder",
            "No Folder",
            Some(ImportVaultName::NoFolder),
        )
    }
}

fn several(out: &mut Preview, vault: usize, title: &str, others: &[&str]) {
    if !others.is_empty() {
        let name = out.vaults[vault].name.clone();
        out.warn(
            Warning::SeveralCollections,
            [
                ("title", title),
                ("vaultName", &name),
                ("others", &others.join(", ")),
            ],
        );
    }
}

pub(super) fn csv(input: &str, out: &mut Preview) -> Parsed<()> {
    let table = csv::Table::read(input, false)?;
    out.shared = table.has("collections");
    let (kind, first) = if out.shared {
        ("collection", "collections")
    } else {
        ("folder", "folder,favorite")
    };
    table.require(&format!("{first},type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp"))?;
    let mut places = HashMap::new();
    for (i, row) in table.rows() {
        out.spend(0)?;
        let get = |key| row.get(key);
        let names = if out.shared {
            get("collections")
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect()
        } else {
            vec![get("folder").trim()]
        };
        let vault = match names.first() {
            None | Some(&"") => unfiled(out),
            Some(name) => *places
                .entry((*name).to_owned())
                .or_insert_with(|| out.vault(&format!("bitwarden-{kind}-{}", i + 1), name, None)),
        };
        let id = format!("{}-row-{}", out.vaults[vault].id, i + 2);
        if !get("archiveddate").trim().is_empty() {
            out.warn(Warning::ArchivedSkipped, [("title", get("name"))]);
            continue;
        }
        let title = out.title(vault, i, get("name"));
        several(out, vault, &title, names.get(1..).unwrap_or_default());
        let category = get("type").trim().to_ascii_lowercase();
        if !matches!(category.as_str(), "login" | "note") {
            out.warn(
                Warning::CategoryFallback,
                [("title", &title), ("sourceCategory", get("type"))],
            );
        }
        if get("reprompt").trim() == "1" {
            out.warn(Warning::RepromptNotSupported, [("title", &title)]);
        }
        let mut fields: Vec<CustomField> = vec![];
        for line in get("fields").replace("\r\n", "\n").split(['\n', '\r']) {
            let pair = line.split_once(": ");
            if let (None, Some(last)) = (pair, fields.last_mut()) {
                last.value.push('\n');
                last.value.push_str(line);
            } else if !line.trim().is_empty() {
                let (label, value) = pair.unwrap_or((line, ""));
                field(
                    &mut fields,
                    &id,
                    if label.trim().is_empty() {
                        "Custom Field"
                    } else {
                        label.trim()
                    },
                    value,
                    Password,
                );
            }
        }
        let draft = if category == "note" {
            note(title, get("notes"), fields)
        } else {
            let mut data = login(
                title,
                "",
                get("login_username"),
                get("login_password"),
                get("notes"),
            );
            data.custom_fields = fields;
            data.urls = get("login_uri").split(',').filter_map(url).collect();
            data.url = data.urls.first().cloned();
            out.code(&mut data, get("login_totp"), &id);
            ItemDraft::Login(data)
        };
        out.add(vault, draft, get("favorite").trim() == "1");
    }
    Ok(())
}

fn number(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| string(v).parse().ok())
}
fn value(v: &Value) -> String {
    if v.is_number() {
        v.to_string()
    } else {
        string(v).into()
    }
}

pub(super) fn json(bytes: &[u8], password: Option<&str>, out: &mut Preview) -> Parsed<()> {
    let mut root: Value =
        serde_json::from_str(text(bytes)?).map_err(|_| Error::InvalidExportDataJson)?;
    if root["encrypted"] == true && root["passwordProtected"] == true && root["salt"].is_string() {
        let data = bitwarden_password::open(
            text(bytes)?.as_bytes(),
            password.ok_or(Error::PasswordRequired)?,
        )
        .map_err(|error| {
            use bitwarden_password::Error::*;
            match error {
                Damaged => Error::ImportDamaged,
                Limit => Error::UnlockLimit,
                Unsupported => Error::ImportUnsupported,
                UnlockFailed => Error::ImportUnlock,
            }
        })?;
        root = serde_json::from_slice(&data).map_err(|_| Error::ImportDamaged)?;
    }
    if !root.is_object() {
        return Err(Error::InvalidExportDataJson.into());
    }
    if root["encrypted"] == true
        || root["passwordProtected"] == true
        || root.get("encKeyValidation_DO_NOT_EDIT").is_some()
        || root["data"].is_string()
    {
        return Err(Error::BitwardenEncryptedExportUnsupported.into());
    }
    out.shared = root["collections"].is_array()
        && (!list(&root["collections"]).is_empty() || !root["folders"].is_array());
    let place = if out.shared { "collection" } else { "folder" };
    let mut vaults = HashMap::new();
    for v in list(&root[format!("{place}s")]) {
        if let (Some(id), Some(name)) = (v["id"].as_str(), v["name"].as_str()) {
            if !id.is_empty() && !name.is_empty() {
                vaults.insert(
                    id,
                    out.vault(&format!("bitwarden-{place}-{id}"), name, None),
                );
            }
        }
    }
    for (i, item) in list(&root["items"]).iter().enumerate() {
        out.spend(0)?;
        if !item.is_object() {
            out.warn(
                Warning::InvalidItem,
                [
                    ("itemNumber", &(i + 1).to_string()),
                    (
                        "vaultName",
                        if out.shared {
                            "No Collection"
                        } else {
                            "No Folder"
                        },
                    ),
                ],
            );
            continue;
        }
        let ids = if out.shared {
            list(&item["collectionIds"])
        } else {
            std::slice::from_ref(&item["folderId"])
        };
        let mut places = ids.iter().filter_map(|id| vaults.get(string(id))).copied();
        let vault = places.next().unwrap_or_else(|| unfiled(out));
        let raw = string(&item["name"]);
        if !string(&item["deletedDate"]).is_empty() {
            out.warn(Warning::DeletedSkipped, [("title", raw)]);
            continue;
        }
        if !string(&item["archivedDate"]).is_empty() {
            out.warn(Warning::ArchivedSkipped, [("title", raw)]);
            continue;
        }
        let title = out.title(vault, i, raw);
        let kind = number(&item["type"]).unwrap_or_default();
        if !(1..=4).contains(&kind) {
            let label = match kind {
                5 => "ssh-key".to_owned(),
                0 => "unknown".to_owned(),
                n => n.to_string(),
            };
            out.warn(
                Warning::UnsupportedItemType,
                [("title", &title), ("sourceCategory", &label)],
            );
            continue;
        }
        let mut named = HashSet::from([vault]);
        let mut names = vec![];
        for other in places.filter(|place| named.insert(*place)) {
            let name = out.vaults[other].name.clone();
            out.spend(name.len())?;
            names.push(name);
        }
        let names: Vec<_> = names.iter().map(|name| name.as_ref()).collect();
        several(out, vault, &title, &names);
        if number(&item["reprompt"]) == Some(1) {
            out.warn(Warning::RepromptNotSupported, [("title", &title)]);
        }
        let id = item_id(&item["id"]).unwrap_or_else(|| format!("bitwarden-item-{}", i + 1));
        let mut fields = vec![];
        for f in list(&item["fields"]).iter().filter(|v| v.is_object()) {
            let label = string(&f["name"]).trim();
            let t = number(&f["type"]);
            if t == Some(3) {
                out.warn(
                    Warning::LinkedFieldSkipped,
                    [("title", &title), ("fieldName", label)],
                );
                continue;
            }
            let val = &f["value"];
            let val = if t == Some(2) {
                if val == true || val == "true" {
                    "true"
                } else {
                    "false"
                }
            } else {
                string(val)
            };
            field(
                &mut fields,
                &id,
                if label.is_empty() {
                    "Custom Field"
                } else {
                    label
                },
                val,
                if t == Some(1) { Password } else { Text },
            );
        }
        let notes = string(&item["notes"]);
        let draft = match kind {
            1 => {
                let l = &item["login"];
                let mut data = login(
                    title,
                    "",
                    string(&l["username"]),
                    string(&l["password"]),
                    notes,
                );
                data.urls = list(&l["uris"])
                    .iter()
                    .filter_map(|u| url(string(&u["uri"])))
                    .collect();
                data.url = data.urls.first().cloned();
                data.custom_fields = fields;
                out.code(&mut data, string(&l["totp"]), &id);
                if !list(&l["fido2Credentials"]).is_empty() {
                    out.warn(Warning::PasskeysSkipped, [("title", &data.title)]);
                }
                data.password_history = list(&item["passwordHistory"])
                    .iter()
                    .filter_map(|e| {
                        Some(PasswordHistoryEntry {
                            password: present(string(&e["password"]))?,
                            changed_at: string(&e["lastUsedDate"]).to_owned(),
                        })
                    })
                    .collect();
                ItemDraft::Login(data)
            }
            2 => note(title, notes, fields),
            3 => {
                let card = &item["card"];
                let month = value(&card["expMonth"]);
                let year = value(&card["expYear"]);
                let expiry_date = expiry(&month, &year);
                if expiry_date.is_none() {
                    for (label, part) in [("expMonth", month), ("expYear", year)] {
                        if !part.is_empty() {
                            field(&mut fields, &id, label, &part, Password);
                        }
                    }
                }
                ItemDraft::CreditCard(CreditCardItemData {
                    title,
                    notes: present(notes),
                    custom_fields: fields,
                    cardholder_name: filled(string(&card["cardholderName"])),
                    card_number: filled(string(&card["number"])),
                    cvv: filled(string(&card["code"])),
                    expiry_date,
                    ..Default::default()
                })
            }
            _ => {
                let get = |key: &str| string(&item["identity"][key]);
                for (key, label) in [
                    ("title", "Title"),
                    ("company", "Company"),
                    ("username", "Username"),
                ] {
                    if let Some(val) = filled(get(key)) {
                        field(&mut fields, &id, label, &val, Text);
                    }
                }
                let mut data = IdentityItemData {
                    title,
                    notes: present(notes),
                    custom_fields: fields,
                    first_name: filled(get("firstName")),
                    middle_name: filled(get("middleName")),
                    last_name: filled(get("lastName")),
                    email: filled(get("email")),
                    ssn: filled(get("ssn")),
                    passport_number: filled(get("passportNumber")),
                    drivers_license: filled(get("licenseNumber")),
                    ..Default::default()
                };
                let street = ["address1", "address2", "address3"]
                    .iter()
                    .filter_map(|key| filled(get(key)))
                    .collect::<Vec<_>>()
                    .join("\n");
                contact(
                    &mut data,
                    &id,
                    get("phone"),
                    [
                        &street,
                        get("city"),
                        get("state"),
                        get("postalCode"),
                        get("country"),
                    ],
                );
                ItemDraft::Identity(data)
            }
        };
        out.add(vault, draft, item["favorite"] == true);
    }
    Ok(())
}
