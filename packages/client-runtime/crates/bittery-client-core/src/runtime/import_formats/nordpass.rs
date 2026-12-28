use super::*;

const LEGACY: &str = "name,url,username,password,note,cardholdername,cardnumber,cvc,expirydate,zipcode,folder,full_name,phone_number,email,address1,address2,city,country,state,type";
const CURRENT: &str = "name,url,additional_urls,username,password,note,cardholdername,cardnumber,cvc,expirydate,zipcode,folder,full_name,phone_number,email,address1,address2,city,country,state,type,custom_fields";

fn array(raw: &str) -> Parsed<Vec<Value>> {
    if raw.is_empty() {
        return Ok(vec![]);
    }
    serde_json::from_str(raw).map_err(|_| Error::ImportDamaged.into())
}

pub(super) fn read(input: &str, out: &mut Preview) -> Parsed<()> {
    let table = csv::Table::read(input, false)?;
    table.layouts(&[LEGACY, CURRENT, &CURRENT.replace("cvc,", "cvc,pin,")])?;
    for (i, row) in table.rows() {
        out.spend(0)?;
        let get = |key| row.get(key);
        if get("type").is_empty() && !row.only_folder() {
            return Err(Error::ImportDamaged.into());
        }
        if matches!(get("type"), "" | "folder") {
            continue;
        }
        let vault = out.folder(get("folder"));
        let title = out.title(vault, i, get("name"));
        let id = format!("nordpass-{i}");
        let mut fields = Vec::new();
        for f in array(get("custom_fields"))? {
            field(
                &mut fields,
                &id,
                f["label"].as_str().ok_or(Error::ImportDamaged)?,
                f["value"].as_str().ok_or(Error::ImportDamaged)?,
                if f["type"] == "text" {
                    CustomFieldKind::Text
                } else {
                    CustomFieldKind::Password
                },
            );
        }
        let notes = present(get("note"));
        let draft = match get("type") {
            "password" => {
                let mut data = login(
                    title,
                    get("url"),
                    get("username"),
                    get("password"),
                    get("note"),
                );
                data.custom_fields = fields;
                for extra in array(get("additional_urls"))? {
                    if let Some(url) = url(extra.as_str().ok_or(Error::ImportDamaged)?) {
                        data.urls.push(url);
                    }
                }
                data.url = data.urls.first().cloned();
                ItemDraft::Login(data)
            }
            "note" => note(title, get("note"), fields),
            "credit_card" => {
                let expiry_date = get("expirydate")
                    .split_once('/')
                    .and_then(|(m, y)| expiry(m, y));
                if expiry_date.is_none() {
                    row.extra(&mut fields, &id, &["expirydate"]);
                }
                ItemDraft::CreditCard(CreditCardItemData {
                    title,
                    notes,
                    custom_fields: fields,
                    expiry_date,
                    card_number: present(get("cardnumber")),
                    cardholder_name: present(get("cardholdername")),
                    cvv: present(get("cvc")),
                    pin: present(get("pin")),
                    billing_address: present(get("zipcode")),
                    ..Default::default()
                })
            }
            "identity" => {
                let mut names = get("full_name").split_whitespace();
                let mut data = IdentityItemData {
                    title,
                    notes,
                    custom_fields: fields,
                    first_name: names.next().map(str::to_owned),
                    last_name: present(&names.collect::<Vec<_>>().join(" ")),
                    email: present(get("email")),
                    ..Default::default()
                };
                let street = [get("address1"), get("address2")]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n");
                contact(
                    &mut data,
                    &id,
                    get("phone_number"),
                    [
                        &street,
                        get("city"),
                        get("state"),
                        get("zipcode"),
                        get("country"),
                    ],
                );
                ItemDraft::Identity(data)
            }
            other => {
                out.warn(
                    Warning::UnsupportedItemType,
                    [("title", &title), ("sourceCategory", other)],
                );
                continue;
            }
        };
        out.add(vault, draft, false);
    }
    Ok(())
}
