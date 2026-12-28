use super::*;
use csv::{Row, Table};

const CREDENTIAL: &str = "username,username2,username3,title,password,note,url,category";
const PAYMENT: &str = "type,account_name,account_holder,cc_number,code,expiration_month,expiration_year,routing_number,account_number,country,issuing_bank";
const PERSONAL: &str = concat!(
    "type,title,first_name,middle_name,last_name,login,date_of_birth,place_of_birth,email,",
    "email_type,item_name,phone_number,address,country,state,city,zip,address_recipient,",
    "address_building,address_apartment,address_floor,address_door_code,job_title,url"
);
const NAMES: [&str; 5] = [
    "credentials.csv",
    "securenotes.csv",
    "payments.csv",
    "ids.csv",
    "personalinfo.csv",
];

pub(super) fn read(members: &[(&str, &[u8])], out: &mut Preview) -> Parsed<()> {
    if let Some((_, zip)) = members
        .iter()
        .find(|(name, _)| name.to_ascii_lowercase().ends_with(".zip"))
    {
        if members.len() != 1 {
            return Err(Error::ArchiveReadFailed.into());
        }
        let files = archive::unpack(zip, 64)?;
        return tables(
            files
                .iter()
                .map(|(name, data)| (name.as_str(), data.as_slice())),
            out,
        );
    }
    tables(members.iter().copied(), out)
}

fn tables<'a>(members: impl Iterator<Item = (&'a str, &'a [u8])>, out: &mut Preview) -> Parsed<()> {
    let mut files = HashMap::new();
    let mut extra = 0;
    for (name, data) in members {
        let key = name
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !NAMES.contains(&key.as_str()) {
            extra += 1;
            continue;
        }
        if files.insert(key, data).is_some() {
            return Err(Error::ArchiveReadFailed.into());
        }
    }
    if files.is_empty() {
        return Err(Error::MissingExportData.into());
    }
    let missing = NAMES
        .into_iter()
        .filter(|name| !files.contains_key(*name))
        .collect::<Vec<_>>();
    if !missing.is_empty() {
        out.warn(Warning::DashlaneMissing, [("files", &missing.join(", "))]);
    }
    if extra > 0 {
        out.warn(Warning::DashlaneExtra, [("count", &extra.to_string())]);
    }
    out.warn(Warning::DashlaneExclusions, []);
    // Selection order must not affect a resumed Import.
    for name in NAMES {
        let Some(bytes) = files.get(name) else {
            continue;
        };
        let table = Table::read(text(bytes)?, false).map_err(|e| {
            if e.0 == Error::CsvEmptyFile {
                Error::ImportDamaged.into()
            } else {
                e
            }
        })?;
        match name {
            "credentials.csv" => table.layouts(&[
                CREDENTIAL,
                &format!("{CREDENTIAL},otpsecret"),
                &format!("{CREDENTIAL},otpurl"),
            ])?,
            "securenotes.csv" => table.layouts(&["title,note"])?,
            "payments.csv" => table.layouts(&[
                PAYMENT,
                &format!("{PAYMENT},note"),
                &format!("{PAYMENT},name"),
                &format!("{PAYMENT},note,name"),
            ])?,
            "ids.csv" => table
                .layouts(&["type,number,name,issue_date,expiration_date,place_of_issue,state"])?,
            _ => table.layouts(&[PERSONAL])?,
        }
        for (i, row) in table.rows() {
            out.spend(0)?;
            let id = format!("dashlane-{name}-{i}");
            let get = |key| row.get(key);
            let vault = out.folder(if get("category").is_empty() {
                "Dashlane"
            } else {
                get("category")
            });
            let person = [get("first_name"), get("middle_name"), get("last_name")]
                .into_iter()
                .filter(|v| !v.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            let raw = [
                get("item_name"),
                get("name"),
                get("account_name"),
                &person,
                get("email"),
                get("type"),
                get("title"),
            ]
            .into_iter()
            .find(|s| !s.is_empty())
            .unwrap_or_default();
            let title = out.title(vault, i, raw);
            let draft = match name {
                "credentials.csv" => {
                    let mut data = login(
                        title,
                        get("url"),
                        get("username"),
                        get("password"),
                        get("note"),
                    );
                    row.extra(&mut data.custom_fields, &id, &["username2", "username3"]);
                    out.code(
                        &mut data,
                        if get("otpurl").is_empty() {
                            get("otpsecret")
                        } else {
                            get("otpurl")
                        },
                        &id,
                    );
                    ItemDraft::Login(data)
                }
                "securenotes.csv" => note(title, get("note"), vec![]),
                "payments.csv" => payment(&row, title, &id),
                "ids.csv" => {
                    let mut data = IdentityItemData {
                        title,
                        ..Default::default()
                    };
                    let number = present(get("number"));
                    match get("type") {
                        "passport" => data.passport_number = number,
                        "license" => data.drivers_license = number,
                        "social_security" => data.ssn = number,
                        "card" => data.identity_card_number = number,
                        _ => row.extra(&mut data.custom_fields, &id, &["number"]),
                    }
                    row.extra(
                        &mut data.custom_fields,
                        &id,
                        &[
                            "type",
                            "issue_date",
                            "expiration_date",
                            "place_of_issue",
                            "state",
                        ],
                    );
                    ItemDraft::Identity(data)
                }
                _ => {
                    let mut data = IdentityItemData {
                        title,
                        first_name: present(get("first_name")),
                        middle_name: present(get("middle_name")),
                        last_name: present(get("last_name")),
                        email: present(get("email")),
                        date_of_birth: present(get("date_of_birth")),
                        ..Default::default()
                    };
                    contact(
                        &mut data,
                        &id,
                        get("phone_number"),
                        [
                            get("address"),
                            get("city"),
                            get("state"),
                            get("zip"),
                            get("country"),
                        ],
                    );
                    row.extra(
                        &mut data.custom_fields,
                        &id,
                        &[
                            "title",
                            "login",
                            "place_of_birth",
                            "email_type",
                            "address_recipient",
                            "address_building",
                            "address_apartment",
                            "address_floor",
                            "address_door_code",
                            "job_title",
                            "url",
                        ],
                    );
                    ItemDraft::Identity(data)
                }
            };
            out.add(vault, draft, false);
        }
    }
    Ok(())
}
fn payment(row: &Row<'_>, title: String, id: &str) -> ItemDraft {
    let get = |key| row.get(key);
    let mut fields = vec![];
    if !get("account_name").is_empty()
        && get("account_name") != title
        && (!get("account_holder").is_empty() || get("cc_number").is_empty())
    {
        row.extra(&mut fields, id, &["account_name"]);
    }
    let bank = [
        "routing_number",
        "account_number",
        "country",
        "issuing_bank",
    ];
    if matches!(get("type"), "payment_card" | "card" | "credit_card")
        || !get("cc_number").is_empty()
    {
        let expiry_date = expiry(get("expiration_month"), get("expiration_year"));
        if expiry_date.is_none() {
            row.extra(&mut fields, id, &["expiration_month", "expiration_year"]);
        }
        row.extra(&mut fields, id, &bank);
        ItemDraft::CreditCard(CreditCardItemData {
            title,
            cardholder_name: present(get("account_holder"))
                .or_else(|| present(get("account_name"))),
            card_number: present(get("cc_number")),
            cvv: present(get("code")),
            expiry_date,
            notes: present(get("note")),
            custom_fields: fields,
            ..Default::default()
        })
    } else {
        row.extra(&mut fields, id, &["type", "account_holder", "code"]);
        row.extra(&mut fields, id, &bank);
        note(title, get("note"), fields)
    }
}
