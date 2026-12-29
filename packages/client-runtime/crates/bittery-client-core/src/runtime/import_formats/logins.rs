//! Single-table login exports. Each reader validates its own layouts before mapping rows.
use super::*;
use csv::{Row, Table};

const KEEPASS: &str = "Account,Login Name,Password,Web Site,Comments";

fn flag(raw: &str) -> Parsed<bool> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "1" | "yes" | "true" => Ok(true),
        "" | "0" | "no" | "false" => Ok(false),
        _ => Err(Error::ImportDamaged.into()),
    }
}

impl Row<'_> {
    fn login(&self, title: String, notes: &str) -> LoginItemData {
        login(
            title,
            self.get("url"),
            self.get("username"),
            self.get("password"),
            notes,
        )
    }

    fn is_blank(&self) -> bool {
        self.get("url").trim().is_empty()
            && self.get("username").trim().is_empty()
            && self.get("password").is_empty()
    }
}

pub(super) fn chrome(input: &str, out: &mut Preview) -> Parsed<()> {
    let table = Table::read(input, false)?;
    table.layouts(&[
        "name,url,username,password,note",
        "name,url,username,password",
    ])?;
    let v = out.vault(
        "chrome-passwords",
        "Chrome Passwords",
        Some(ImportVaultName::ChromePasswords),
    );
    for (i, row) in table.rows() {
        out.spend(0)?;
        let mut name = row.get("name").trim();
        let address = row.get("url").trim();
        if name.is_empty() && address.to_ascii_lowercase().starts_with("android://") {
            if let Some((_, package)) = address.split_once('@') {
                name = package.trim_end_matches('/');
            }
        }
        let title = out.title(v, i, name);
        out.add(
            v,
            ItemDraft::Login(row.login(title, row.get("note"))),
            false,
        );
    }
    Ok(())
}

pub(super) fn firefox(input: &str, out: &mut Preview) -> Parsed<()> {
    let table = Table::read(input, false)?;
    table.require("url,username,password,httpRealm,formActionOrigin,guid,timeCreated,timeLastUsed,timePasswordChanged")?;
    let v = out.vault("firefox-logins", "Firefox", None);
    for (i, row) in table.rows() {
        out.spend(0)?;
        let address = row.get("url").trim();
        if address.eq_ignore_ascii_case("chrome://firefoxaccounts") {
            out.warn(Warning::SyncAccountSkipped, []);
            continue;
        }
        if row.is_blank() {
            out.warn(
                Warning::InvalidItem,
                [
                    ("itemNumber", &(i + 1).to_string()),
                    ("vaultName", "Firefox"),
                ],
            );
            continue;
        }
        let parsed = url::Url::parse(address).ok().filter(|u| u.has_host());
        let name = parsed
            .as_ref()
            .map(|u| {
                u[url::Position::BeforeHost..url::Position::AfterPort].trim_start_matches("www.")
            })
            .unwrap_or(address);
        let mut data = row.login(out.title(v, i, name), "");
        let realm = row.get("httprealm").trim();
        if !realm.is_empty() {
            field(
                &mut data.custom_fields,
                &format!("firefox-row-{}", i + 2),
                "HTTP Realm",
                realm,
                CustomFieldKind::Text,
            );
        }
        out.add(v, ItemDraft::Login(data), false);
    }
    Ok(())
}

pub(super) fn keepassxc(input: &str, out: &mut Preview) -> Parsed<()> {
    let table = Table::read(input, false)?;
    if table.matches(KEEPASS) {
        return Err(Error::KeepassxcKeepass1ExportUnsupported.into());
    }
    table.layouts(&[
        "group,title,username,password,url,notes,totp,icon,last modified,created",
        "group,title,username,password,url,notes",
    ])?;
    for (i, row) in table.rows() {
        out.spend(0)?;
        let name = row
            .get("group")
            .split_once('/')
            .map(|(_, path)| path.trim())
            .unwrap_or_default();
        let v = if name.is_empty() {
            out.vault(
                "keepassxc-no-group",
                "No Group",
                Some(ImportVaultName::NoGroup),
            )
        } else {
            out.folder(name)
        };
        let otp = row.get("totp").trim();
        let notes = row.get("notes");
        let raw = row.get("title").trim();
        if raw.is_empty() && row.is_blank() && notes.is_empty() && otp.is_empty() {
            let name = out.vaults[v].name.clone();
            out.warn(
                Warning::InvalidItem,
                [("itemNumber", &(i + 1).to_string()), ("vaultName", &name)],
            );
            continue;
        }
        let mut data = row.login(out.title(v, i, raw), notes);
        out.code(&mut data, otp, &format!("keepassxc-row-{}", i + 2));
        out.add(v, ItemDraft::Login(data), false);
    }
    Ok(())
}

pub(super) fn keepass1(input: &str, out: &mut Preview) -> Parsed<()> {
    let table = Table::read(input, true)?;
    table.layouts(&[KEEPASS])?;
    let v = out.folder("KeePass");
    for (i, row) in table.rows() {
        out.spend(0)?;
        let title = out.title(v, i, row.get("account"));
        let data = login(
            title,
            row.get("web site"),
            row.get("login name"),
            row.get("password"),
            row.get("comments"),
        );
        out.add(v, ItemDraft::Login(data), false);
    }
    Ok(())
}

pub(super) fn safari(input: &str, out: &mut Preview) -> Parsed<()> {
    let table = Table::read(input, false)?;
    table.layouts(&[
        "Title,URL,Username,Password,Notes,OTPAuth",
        "Title,URL,Username,Password,Notes",
        "Title,URL,Username,Password",
    ])?;
    let v = out.folder("Apple Passwords");
    for (i, row) in table.rows() {
        out.spend(0)?;
        let mut data = row.login(out.title(v, i, row.get("title")), row.get("notes"));
        out.code(&mut data, row.get("otpauth"), &format!("apple-{i}"));
        out.add(v, ItemDraft::Login(data), false);
    }
    Ok(())
}

pub(super) fn one_password(input: &str, out: &mut Preview) -> Parsed<()> {
    let table = Table::read(input, false)?;
    table.layouts(&["Title,Url,Username,Password,OTPAuth,Favorite,Archived,Tags,Notes"])?;
    let v = out.folder("1Password");
    for (i, row) in table.rows() {
        out.spend(0)?;
        let raw = row.get("title");
        if flag(row.get("archived"))? {
            out.warn(Warning::ArchivedSkipped, [("title", raw)]);
            continue;
        }
        let mut data = row.login(out.title(v, i, raw), row.get("notes"));
        data.tags = row
            .get("tags")
            .split(',')
            .filter_map(|s| present(s.trim()))
            .collect();
        out.code(&mut data, row.get("otpauth"), &format!("1password-{i}"));
        out.add(v, ItemDraft::Login(data), flag(row.get("favorite"))?);
    }
    Ok(())
}

pub(super) fn lastpass(input: &str, out: &mut Preview) -> Parsed<()> {
    let table = Table::read(input, false)?;
    table.layouts(&[
        "url,username,password,extra,name,grouping,fav",
        "url,username,password,totp,extra,name,grouping,fav",
        "url,username,password,extra,name,grouping,fav,totp",
    ])?;
    for (i, row) in table.rows() {
        out.spend(0)?;
        let v = out.folder(row.get("grouping"));
        let title = out.title(v, i, row.get("name"));
        let favorite = flag(row.get("fav"))?;
        let notes = row.get("extra");
        let draft = if row
            .get("url")
            .trim_end_matches('/')
            .eq_ignore_ascii_case("http://sn")
        {
            let kind = notes.to_ascii_lowercase();
            if kind.starts_with("notetype:") && !kind.starts_with("notetype:generic") {
                out.warn(Warning::StructuredNote, [("title", &title)]);
            }
            note(title, notes, vec![])
        } else {
            let mut data = row.login(title, notes);
            out.code(&mut data, row.get("totp"), &format!("lastpass-{i}"));
            ItemDraft::Login(data)
        };
        out.add(v, draft, favorite);
    }
    Ok(())
}
