use super::*;
use crate::{TotpAlgorithm, TotpDigits};
use serde_json::json;
use std::io::{Cursor, Write};
use zip::{write::SimpleFileOptions, ZipWriter};
use ImportFormat::*;

fn open(format: ImportFormat, name: &str, bytes: &[u8]) -> Parsed<OpenedImport> {
    parse(
        format,
        &[ImportSource {
            name: name.into(),
            size: bytes.len() as u32,
        }],
        bytes,
        None,
        None,
    )
}
fn preview(format: ImportFormat, name: &str, bytes: &[u8]) -> (Vec<ImportVault>, Vec<Warning>) {
    let OpenedImport::Preview {
        vaults, warnings, ..
    } = open(format, name, bytes).unwrap()
    else {
        panic!()
    };
    (vaults, warnings.into_iter().map(|w| w.code).collect())
}
fn login_named<'a>(vaults: &'a [ImportVault], name: &str) -> &'a LoginItemData {
    vaults
        .iter()
        .flat_map(|v| &v.items)
        .find_map(|it| match &it.draft {
            ItemDraft::Login(l) if l.title == name => Some(l),
            _ => None,
        })
        .unwrap()
}
fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in entries {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap().into_inner()
}
fn code_at(item: &ImportItemDraft, timestamp: u64) -> String {
    let code = item.draft.totp().unwrap();
    let algorithm = match code.algorithm {
        TotpAlgorithm::Sha1 => "SHA1",
        TotpAlgorithm::Sha256 => "SHA256",
        TotpAlgorithm::Sha512 => "SHA512",
    };
    let digits = match code.digits {
        TotpDigits::Six => 6,
        TotpDigits::Seven => 7,
        TotpDigits::Eight => 8,
    };
    bittery_crypto_core::generate_totp_at(
        code.key,
        algorithm,
        digits,
        code.period.into(),
        timestamp,
    )
    .unwrap()
}

const CSV: &[(ImportFormat, &str)] = &[
    (Safari, include_str!("fixtures/providers/safari.csv")),
    (Lastpass, include_str!("fixtures/providers/lastpass.csv")),
    (Keepass1, include_str!("fixtures/providers/keepass1.csv")),
    (
        OnePasswordCsv,
        include_str!("fixtures/providers/1password-csv.csv"),
    ),
    (Nordpass, include_str!("fixtures/providers/nordpass.csv")),
    (Chrome, include_str!("fixtures/chrome/chromium-sorted.csv")),
    (Firefox, include_str!("fixtures/firefox/logins.csv")),
    (
        Keepassxc,
        include_str!("fixtures/keepassxc/keepassxc-2.7.8-macos.csv"),
    ),
    (
        Bitwarden,
        include_str!("fixtures/bitwarden/individual-export.csv"),
    ),
];

#[test]
fn no_partial_preview_after_a_bad_header_row_or_quote() {
    for &(format, source) in CSV {
        for data in [
            source.replacen(|c: char| c.is_ascii_alphabetic(), "Z", 1),
            format!("{source}\n\"one\",\"two\""),
            format!("{source}\n\"open"),
        ] {
            assert!(
                open(format, "file.csv", data.as_bytes()).is_err(),
                "{format:?}"
            );
        }
        let bom = format!("\u{feff}{source}");
        assert_eq!(
            preview(format, "file.CSV", bom.as_bytes()),
            preview(format, "file.csv", source.as_bytes())
        );
    }
    for (text, code) in [
        ("Name,name", Error::CsvDuplicateHeader),
        (
            "name,url,username,password\nA,B,C,D\nE,F",
            Error::CsvRowColumnMismatch,
        ),
        ("a,b\nx\"y,z", Error::CsvMalformedQuoting),
        ("a,b\n\"x\"y,z", Error::CsvMalformedQuoting),
        ("a,b\n\"x", Error::CsvMalformedQuoting),
        ("username,name,url,password", Error::CsvUnknownHeaderVariant),
    ] {
        assert_eq!(open(Chrome, "a.csv", text.as_bytes()).unwrap_err().0, code);
    }
    let err = open(
        Chrome,
        "a.csv",
        b"\r\nname,url,username,password\r\n\"A\r\nB\",c,d,e\r\n\r\nX,Y",
    )
    .unwrap_err();
    assert_eq!(err.1["rowNumber"].as_ref(), "6");
    assert_eq!(
        open(Chrome, "a.csv", &[0xff]).unwrap_err().0,
        Error::ReadExportDataFailed
    );
    assert_eq!(
        open(Firefox, "a.csv", b"name,url,username,password")
            .unwrap_err()
            .0,
        Error::CsvMissingHeader
    );
    assert!(preview(Chrome, "a.csv", b"\n\r\n ").0.is_empty());
    assert!(preview(Chrome, "a.csv", b"name,url,username,password")
        .0
        .is_empty());
}

#[test]
fn browser_logins_preserve_android_origins_realms_whitespace_and_line_breaks() {
    let (vaults,warnings)=preview(Chrome,"export.csv",b"name,url,username,password,note\r\n,android://abc@org.app/,  Jo  ,  1  ,\"a\r\nb\"\r\n,,a,b,");
    let l = login_named(&vaults, "org.app");
    assert_eq!(l.url.as_deref(), Some("android://abc@org.app/"));
    assert_eq!(l.username.as_deref(), Some("  Jo  "));
    assert_eq!(l.password.as_deref(), Some("  1  "));
    assert_eq!(l.notes.as_deref(), Some("a\r\nb"));
    assert_eq!(warnings, [Warning::MissingTitle]);
    for file in [
        include_bytes!("fixtures/chrome/chromium-single-password.csv").as_slice(),
        include_bytes!("fixtures/chrome/chromium-single-password-windows.csv"),
        include_bytes!("fixtures/chrome/chromium-android-and-web.csv"),
        include_bytes!("fixtures/chrome/bitwarden-spec-android.csv"),
        include_bytes!("fixtures/chrome/bitwarden-spec-simple-password.csv"),
    ] {
        assert!(!preview(Chrome, "chrome.csv", file).0.is_empty());
    }
    let (vaults, warnings) = preview(
        Firefox,
        "logins.csv",
        include_bytes!("fixtures/firefox/logins.csv"),
    );
    assert_eq!(vaults[0].items.len(), 9);
    assert_eq!(warnings, [Warning::SyncAccountSkipped]);
    let realm = &login_named(&vaults, "intranet.example.com").custom_fields[0];
    assert_eq!(
        (&*realm.label, &*realm.value),
        ("HTTP Realm", "Restricted Area")
    );
    assert_eq!(
        login_named(&vaults, "quote.example.com")
            .password
            .as_deref(),
        Some("pa\"ss,word")
    );
    assert!(login_named(&vaults, "example.org").username.is_none());
    assert_eq!(
        login_named(&vaults, "www7.example.com:8080")
            .username
            .as_deref(),
        Some("port-user")
    );
}

#[test]
fn keepass_csv_dialects_are_distinct() {
    let old = include_bytes!("fixtures/providers/keepass1.csv");
    let (v, _) = preview(Keepass1, "a.csv", old);
    let l = login_named(&v, "Frühling");
    assert_eq!(l.username.as_deref(), Some("Jörg"));
    assert_eq!(l.password.as_deref(), Some("  q\"uote  "));
    assert_eq!(l.notes.as_deref(), Some("C:\\folder\nzweite Zeile"));
    assert!(open(
        Keepass1,
        "a.csv",
        b"Account,Login Name,Password,Web Site,Comments"
    )
    .is_err());
    assert_eq!(
        open(
            Keepassxc,
            "a.csv",
            b"\"Account\",\"Login Name\",\"Password\",\"Web Site\",\"Comments\""
        )
        .unwrap_err()
        .0,
        Error::KeepassxcKeepass1ExportUnsupported
    );
    for (data, modern) in [
        (
            include_bytes!("fixtures/keepassxc/keepassxc-2.7.8-macos.csv").as_slice(),
            true,
        ),
        (
            include_bytes!("fixtures/keepassxc/keepassxc-2.6.2-six-column.csv").as_slice(),
            false,
        ),
    ] {
        let (v, w) = preview(Keepassxc, "a.csv", data);
        assert!(v.iter().any(|v| &*v.name == "Work/Servers"));
        assert_eq!(v[0].name_code, Some(ImportVaultName::NoGroup));
        assert_eq!(
            login_named(&v, "Jenkins").password.as_deref(),
            Some("pa\"ss,word")
        );
        assert!(w.contains(&Warning::InvalidItem));
        assert_eq!(w.contains(&Warning::TotpSettingsUnsupported), modern);
        assert_eq!(
            login_named(&v, "Broker").totp_secret.as_deref(),
            modern.then_some("KZXW6ZDPNZSA====")
        );
    }
}

#[test]
fn otp_columns_produce_the_rfc_6238_code_and_keep_secrets_exactly() {
    for (format, name, data) in [
        (
            Safari,
            "a.csv",
            include_bytes!("fixtures/providers/safari.csv").as_slice(),
        ),
        (
            Lastpass,
            "a.csv",
            include_bytes!("fixtures/providers/lastpass.csv"),
        ),
        (
            OnePasswordCsv,
            "a.csv",
            include_bytes!("fixtures/providers/1password-csv.csv"),
        ),
        (
            Dashlane,
            "a.zip",
            include_bytes!("fixtures/providers/dashlane.zip"),
        ),
    ] {
        let (vaults, warnings) = preview(format, name, data);
        let item = &vaults[0].items[0];
        let login = login_named(&vaults, "A, B");
        assert_eq!(login.password.as_deref(), Some("  q\"uote  "));
        assert_eq!(login.username.as_deref(), Some("Jo"));
        assert_eq!(login.url.as_deref(), Some("https://example.org"));
        assert_eq!(login.notes.as_deref(), Some("line 1\nline 2"));
        assert_eq!(
            code_at(item, 59),
            if format == Lastpass {
                "287082"
            } else {
                "94287082"
            }
        );
        if format == OnePasswordCsv {
            assert!(item.favorite);
            assert_eq!(warnings, [Warning::ArchivedSkipped]);
            assert_eq!(login.tags, ["Blue", "Green"]);
        }
        if format == Lastpass {
            assert!(item.favorite);
            assert_eq!(warnings, [Warning::StructuredNote]);
            assert_eq!(&*vaults[0].name, "Club");
            let ItemDraft::SecureNote(note) = &vaults[1].items[0].draft else {
                panic!()
            };
            assert_eq!(note.note, "NoteType:Credit Card\nNumber:1234");
        }
    }
    let (vaults, warnings) = preview(
        Safari,
        "a.csv",
        b"Title,URL,Username,Password,Notes,OTPAuth\nMail,,,,,steam://secret",
    );
    let login = login_named(&vaults, "Mail");
    assert_eq!(warnings, [Warning::TotpKeptInField]);
    assert!(login.totp_secret.is_none());
    assert_eq!(login.custom_fields[0].field_type, CustomFieldKind::Password);
    assert_eq!(login.custom_fields[0].value, "steam://secret");
}

#[test]
fn nordpass_maps_each_supported_category() {
    let (v, _) = preview(
        Nordpass,
        "n.csv",
        include_bytes!("fixtures/providers/nordpass.csv"),
    );
    let items = &v[0].items;
    let login = login_named(&v, "Mail");
    assert_eq!(login.urls, ["https://example.org", "https://example.net"]);
    assert_eq!(login.custom_fields[0].value, "0123");
    assert_eq!(login.custom_fields[0].field_type, CustomFieldKind::Password);
    let ItemDraft::CreditCard(card) = &items[1].draft else {
        panic!()
    };
    assert_eq!(card.expiry_date.as_deref(), Some("01/2031"));
    assert_eq!(card.pin.as_deref(), Some("2345"));
    let ItemDraft::Identity(person) = &items[2].draft else {
        panic!()
    };
    assert_eq!(person.addresses[0].city, "Berlin");
    let ItemDraft::SecureNote(note) = &items[3].draft else {
        panic!()
    };
    assert_eq!(note.note, "line 1\nline 2");
}

#[test]
fn dashlane_is_atomic_and_selection_order_does_not_change_resume() {
    let bytes = include_bytes!("fixtures/providers/dashlane.zip");
    let (vaults, warnings) = preview(Dashlane, "a.zip", bytes);
    assert_eq!(warnings, [Warning::DashlaneExclusions]);
    assert_eq!(login_named(&vaults, "A, B").custom_fields[0].value, "Jo2");
    let items = &vaults[1].items;
    let ItemDraft::CreditCard(card) = &items[1].draft else {
        panic!()
    };
    assert_eq!(card.expiry_date.as_deref(), Some("03/2031"));
    assert_eq!(card.cvv.as_deref(), Some("012"));
    let ItemDraft::SecureNote(bank) = &items[2].draft else {
        panic!()
    };
    assert!(bank.custom_fields.iter().any(|f| f.value == "123"));
    let ItemDraft::Identity(passport) = &items[3].draft else {
        panic!()
    };
    assert_eq!(passport.passport_number.as_deref(), Some("123"));
    let ItemDraft::Identity(person) = &items[4].draft else {
        panic!()
    };
    assert_eq!(person.email.as_deref(), Some("jo@example.org"));
    let members = archive::unpack(bytes, 64).unwrap();
    let mut members = members.iter().collect::<Vec<_>>();
    let mut previous = None;
    for _ in 0..2 {
        let mut sources = vec![];
        let mut data = vec![];
        for (name, bytes) in &members {
            sources.push(ImportSource {
                name: name.as_str().into(),
                size: bytes.len() as u32,
            });
            data.extend_from_slice(bytes);
        }
        let OpenedImport::Preview {
            vaults: v, hash, ..
        } = parse(Dashlane, &sources, &data, None, None).unwrap()
        else {
            panic!()
        };
        assert_eq!(vaults, v);
        if let Some(first) = previous {
            assert_eq!(hash, first);
        }
        previous = Some(hash);
        members.reverse();
    }
    let note = ("securenotes.csv", b"title,note\nA,B".as_slice());
    let partial = zip(&[note, ("wifi.csv", b"ignored")]);
    assert_eq!(
        preview(Dashlane, "a.zip", &partial).1,
        [
            Warning::DashlaneMissing,
            Warning::DashlaneExtra,
            Warning::DashlaneExclusions
        ]
    );
    for bad in [
        zip(&[note, ("ids.csv", b"wrong,header")]),
        zip(&[note, ("payments.csv", b"")]),
        zip(&[note, ("folder/securenotes.csv", note.1)]),
        zip(&[("other.csv", note.1)]),
        zip(&[("../securenotes.csv", note.1)]),
        vec![0; 30],
    ] {
        assert!(open(Dashlane, "a.zip", &bad).is_err());
    }
}

#[test]
fn bitwarden_personal_and_organization_exports() {
    let (v, w) = preview(
        Bitwarden,
        "a.json",
        include_bytes!("fixtures/bitwarden/individual-export.json"),
    );
    assert_eq!(v.len(), 3);
    assert_eq!(
        w,
        [Warning::LinkedFieldSkipped, Warning::UnsupportedItemType]
    );
    let figma = login_named(&v, "Figma");
    assert_eq!(figma.password_history.len(), 1);
    assert_eq!(figma.custom_fields.len(), 2);
    let google = login_named(&v, "Google");
    assert_eq!(google.urls, ["https://google.com", "https://google.de"]);
    assert_eq!(google.totp_period, Some(60));
    assert_eq!(google.totp_algorithm, Some(TotpAlgorithm::Sha256));
    let (csv_vaults, _) = preview(
        Bitwarden,
        "a.csv",
        include_bytes!("fixtures/bitwarden/individual-export.csv"),
    );
    assert_eq!(login_named(&csv_vaults, "Figma").custom_fields.len(), 3);
    for vaults in [&v, &csv_vaults] {
        for (title, expected) in [("Figma", "742275"), ("Google", "45806924")] {
            let item = vaults
                .iter()
                .flat_map(|v| &v.items)
                .find(|it| it.draft.title() == title)
                .unwrap();
            assert_eq!(code_at(item, 1_234_567_890), expected);
        }
    }
    let org = json!({"collections":[{"id":"a","name":"First"},{"id":"b","name":"Second"}],"items":[
        {"name":"Site","type":1,"collectionIds":["a","b"],"favorite":true,"login":{"password":"  secret  ","fido2Credentials":[{}]}},
        {"type":2,"name":"Note","notes":"body"},{"deletedDate":"yesterday"},{"archivedDate":"now"}]});
    let OpenedImport::Preview {
        vaults,
        warnings,
        is_shared,
        ..
    } = open(Bitwarden, "a.json", org.to_string().as_bytes()).unwrap()
    else {
        panic!()
    };
    assert!(is_shared);
    assert_eq!(
        warnings.iter().map(|w| w.code).collect::<Vec<_>>(),
        [
            Warning::SeveralCollections,
            Warning::PasskeysSkipped,
            Warning::DeletedSkipped,
            Warning::ArchivedSkipped
        ]
    );
    assert_eq!(vaults.len(), 2);
    assert_eq!(&*vaults[0].name, "First");
    assert_eq!(vaults[1].name_code, Some(ImportVaultName::NoCollection));
    assert!(vaults[0].items[0].favorite);
    assert_eq!(
        login_named(&vaults, "Site").password.as_deref(),
        Some("  secret  ")
    );
    let csv=b"collections,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp\n\"A,B\",login,Site,,\"Label: value\nline 2\",1,,user,pw,";
    let (v, w) = preview(Bitwarden, "org.csv", csv);
    assert_eq!(
        w,
        [Warning::SeveralCollections, Warning::RepromptNotSupported]
    );
    assert_eq!(
        login_named(&v, "Site").custom_fields[0].value,
        "value\nline 2"
    );
}

#[test]
fn encrypted_formats_offer_a_password_only_for_supported_envelopes() {
    assert_eq!(
        open(
            Bitwarden,
            "a.json",
            br#"{"encrypted":true,"passwordProtected":false}"#
        )
        .unwrap_err()
        .0,
        Error::BitwardenEncryptedExportUnsupported
    );
    assert_eq!(
        open(Bitwarden, "a.zip", b"PK").unwrap_err().0,
        Error::BitwardenAttachmentExportUnsupported
    );
    for (format, name, bytes) in [
        (
            Kdbx,
            "renamed.backup",
            include_bytes!("fixtures/xc.kdbx").as_slice(),
        ),
        (
            Bitwarden,
            "test.json",
            include_bytes!("fixtures/argon2id.json"),
        ),
        (
            Bitwarden,
            "test.json",
            include_bytes!("fixtures/pbkdf2.json"),
        ),
    ] {
        assert_eq!(
            open(format, name, bytes).unwrap_err().0,
            Error::PasswordRequired
        );
        let sources = [ImportSource {
            name: name.into(),
            size: bytes.len() as u32,
        }];
        let OpenedImport::Preview { vaults, .. } =
            parse(format, &sources, bytes, Some("fixture"), None).unwrap()
        else {
            panic!()
        };
        assert!(!vaults.is_empty());
    }
}

#[test]
fn one_password_maps_vaults_categories_and_loss_warnings() {
    let data = zip(&[(
        "example/export.data",
        include_bytes!("fixtures/providers/1pux.json"),
    )]);
    let (v, w) = preview(OnePasswordArchive, "a.1pux", &data);
    assert_eq!(
        w,
        [
            Warning::DocumentsSkipped,
            Warning::AttachmentsSkipped,
            Warning::CategoryFallback,
            Warning::ArchivedSkipped
        ]
    );
    assert_eq!(v.len(), 2);
    assert!(v[0].items[0].favorite);
    let login = login_named(&v, "GitHub");
    assert_eq!(login.password.as_deref(), Some("hunter2"));
    assert_eq!(login.url.as_deref(), Some("https://github.com"));
    assert_eq!(login.urls, ["https://github.com/login"]);
    let ItemDraft::CreditCard(card) = &v[0].items[1].draft else {
        panic!()
    };
    assert_eq!(card.pin.as_deref(), Some("0815"));
    assert_eq!(card.expiry_date.as_deref(), Some("08/2032"));
    let ItemDraft::Identity(person) = &v[1].items[0].draft else {
        panic!()
    };
    assert_eq!(person.addresses[0].city, "San Francisco");
    assert_eq!(person.phone_numbers[0].number, "+1 555 0100");
    let ItemDraft::Authenticator(otp) = &v[1].items[1].draft else {
        panic!()
    };
    assert_eq!(otp.totp_issuer.as_deref(), Some("AWS"));
}

#[test]
fn one_password_never_moves_concealed_fields_to_visible_places() {
    let item = json!({"categoryUuid":"005","overview":{"title":"Site","tags":["Blue"," "]},
        "details":{"password":"  secret  ","passwordHistory":[{"time":1600000000,"value":"old"}],
        "sections":[{"fields":[{"title":"Website","value":{"concealed":"hidden.example"}},
        {"title":"Login PIN","value":{"concealed":"12"}},{"title":"Verify password","value":{"concealed":"other"}},
        {"title":"One","value":{"totp":"otpauth://totp/App?secret=AAAAAAAAAAAAAAAA"}},
        {"title":"Two","value":{"totp":"otpauth://totp/App?secret=BBBBBBBBBBBBBBBB"}},
        {"title":"Document","value":{"file":{"fileName":"hello.txt","documentId":"doc"}}}]}]}});
    let root = json!({"items":[item,{"categoryUuid":"006","title":"Scan","details":{"documentAttributes":{"fileName":"scan.pdf","documentId":"two"}}}]});
    let data = zip(&[
        ("export.data", root.to_string().as_bytes()),
        ("files/doc___hello.txt", b"hello"),
        ("files/two___scan.pdf", b"scan"),
    ]);
    let (v, w) = preview(OnePasswordArchive, "a.1pux", &data);
    assert_eq!(w, [Warning::TotpKeptInField]);
    let login = login_named(&v, "Site");
    assert!(login.url.is_none() && login.username.is_none());
    assert_eq!(login.password.as_deref(), Some("  secret  "));
    assert_eq!(
        login.password_history[0].changed_at,
        "2020-09-13T12:26:40.000Z"
    );
    assert_eq!(login.tags, ["Blue"]);
    assert_eq!(login.totp_secret.as_deref(), Some("AAAAAAAAAAAAAAAA"));
    assert_eq!(login.custom_fields.len(), 4);
    assert!(login
        .custom_fields
        .iter()
        .all(|f| f.field_type == CustomFieldKind::Password));
    assert!(matches!(v[0].items[1].draft, ItemDraft::SecureNote(_)));
    assert_eq!(v[0].files.len(), 2);
    assert_eq!(v[0].files[1].item, 1);
    assert!(matches!(
        v[0].files[0].source,
        ImportFileSource::Archive { size: 5, .. }
    ));
}

#[test]
fn the_resume_hash_depends_on_content_and_the_size_must_match() {
    let hash = |name, bytes: &[u8]| {
        let OpenedImport::Preview { hash, .. } = open(Chrome, name, bytes).unwrap() else {
            panic!()
        };
        hash
    };
    let data = b"name,url,username,password\nsite,,,a";
    assert_eq!(hash("a.csv", data), hash("renamed.csv", data));
    assert_ne!(
        hash("a.csv", data),
        hash("a.csv", b"name,url,username,password\nsite,,,b")
    );
    let source = [ImportSource {
        name: "a.csv".into(),
        size: 3,
    }];
    assert_eq!(
        parse(Chrome, &source, data, None, None).unwrap_err().0,
        Error::ImportDamaged
    );
    assert_eq!(
        parse(Chrome, &source, b"ab", None, None).unwrap_err().0,
        Error::ImportDamaged
    );
}

#[tokio::test]
async fn bittery_passkeys_survive_the_round_trip_without_appearing_in_the_preview() {
    use crate::runtime::{
        export::open_whole,
        test_files::chosen,
        test_runtime::{account, TestRuntime},
        test_server::{Holds, TestServer},
    };
    let server = TestServer::new();
    server.add_vault("home", Holds::AsOwner);
    let device = TestRuntime::start(&server).await;
    let passkey = json!({"credentialId":"id","rpId":"example.test","rpName":"Example",
        "userHandle":"a","userName":"Ada","userDisplayName":"Ada","privateKey":"PRIVATE_MARKER",
        "publicKey":"public","algorithm":-7,"signCount":1,"transports":["internal"],"createdAt":"2026-01-01T00:00:00Z"});
    let root = json!({"vaults":[{"name":"Personal","id":"p"}],"items":[{"vaultId":"p","id":"a","category":"login",
        "favorite":true,"data":{"title":"Sign in","passkeys":[passkey]},"attachments":[
            {"filename":"a.txt","path":"files/a/0-a.txt"},{"filename":"a.txt","path":"files/a/1-a.txt"}]},
        {"vaultId":"p","category":"totp","data":{"title":"OTP","totpSecret":"AAAAAAAAAAAAAAAA"}}]});
    let bytes = zip(&[
        ("export.json", root.to_string().as_bytes()),
        ("files/a/0-a.txt", b"first"),
        ("files/a/1-a.txt", b"next"),
    ]);
    let request = RuntimeRequest::OpenImport {
        account_id: account(),
        format: BitteryBttrx,
        password: None,
        key_file: None,
        sources: vec![ImportSource {
            name: "own.bttrx".into(),
            size: bytes.len() as u32,
        }],
    };
    let response = device.request_with(request, chosen(&bytes)).await.unwrap();
    assert!(device.operations().is_empty());
    assert!(!serde_json::to_string(&response)
        .unwrap()
        .contains("PRIVATE_MARKER"));
    let RuntimeResponse::ImportOpened {
        result:
            OpenedImport::Preview {
                mut vaults,
                warnings,
                ..
            },
    } = response
    else {
        panic!()
    };
    assert!(warnings.is_empty());
    let v = vaults.remove(0);
    assert_eq!(v.files.len(), 2);
    assert_eq!(v.files[1].item, 0);
    assert!(matches!(
        v.files[1].source,
        ImportFileSource::Archive { size: 4, .. }
    ));
    assert!(v.items[0].favorite && v.items[0].sealed_passkeys.is_some());
    assert!(matches!(v.items[1].draft, ItemDraft::Authenticator(_)));
    let plan = |reservation| RuntimeRequest::PlanImportBatch {
        account_id: account(),
        count: 2,
        reservation,
    };
    let RuntimeResponse::ImportBatchPlanned {
        action: ImportBatchAction::Send,
        item_ids,
        operation_id,
        reservation,
    } = device.request(plan(None)).await.unwrap()
    else {
        panic!()
    };
    let batch = |items| RuntimeRequest::ImportItems {
        account_id: account(),
        reservation: Some(reservation.clone()),
        vault_id: "home".into(),
        items,
    };
    assert!(device.request(plan(Some("forged".into()))).await.is_err());
    assert!(device
        .request(batch(vec![v.items[0].clone()]))
        .await
        .is_err());
    let mut broken = v.items.clone();
    broken[0].sealed_passkeys = Some("broken".into());
    assert!(device.request(batch(broken)).await.is_err());
    let accepted = device.accept(batch(v.items.clone())).await;
    assert_eq!(accepted.item_ids, item_ids);
    assert_eq!(accepted.operation_id, operation_id);
    assert!(device.request(batch(v.items)).await.is_err());
    assert!(matches!(
        device.request(plan(Some(reservation))).await.unwrap(),
        RuntimeResponse::ImportBatchPlanned {
            action: ImportBatchAction::Follow,
            ..
        }
    ));
    device.wait_a_while().await;
    let session = device.runtime.session(&account()).unwrap();
    let item = device.item(&accepted.item_ids[0]).unwrap();
    let shown = session.shown();
    let draft = open_whole(shown.state.as_ref().unwrap(), &session, &item).unwrap();
    let ItemDraft::Login(login) = draft else {
        panic!()
    };
    assert_eq!(login.passkeys[0].private_key, "PRIVATE_MARKER");
}

#[test]
fn one_password_password_designation_overrides_visible_name_hints() {
    for name in ["user[password]", "website-password", "login", "notes"] {
        let root = json!({"items":[{"categoryUuid":"001","overview":{"title":"Site"},
            "details":{"loginFields":[{"name":name,"type":"P","designation":"password","value":"demo-only"}]}}]});
        let data = zip(&[("export.data", root.to_string().as_bytes())]);
        let (vaults, _) = preview(OnePasswordArchive, "test.1pux", &data);
        let login = login_named(&vaults, "Site");
        assert_eq!(login.password.as_deref(), Some("demo-only"));
        assert!(login.username.is_none() && login.url.is_none() && login.notes.is_none());
    }
}

#[test]
fn one_password_keeps_bank_fields_and_unsupported_codes_on_notes() {
    let root = json!({"items":[
        {"categoryUuid":"101","overview":{"title":"Bank"},"details":{"sections":[{"fields":[
            {"title":"IBAN","value":{"string":"DE00"}},
            {"title":"PIN","value":{"concealed":"0123"}}
        ]}]}},
        {"category":"otp","title":"Site","details":{"otp":"steam://example"}}
    ]});
    let data = zip(&[("export.data", root.to_string().as_bytes())]);
    let (vaults, warnings) = preview(OnePasswordArchive, "test.1pux", &data);
    assert_eq!(
        warnings,
        [Warning::TotpKeptInField, Warning::TotpSecretMissing]
    );
    let [bank, code] = vaults[0].items.as_slice() else {
        panic!()
    };
    let (ItemDraft::SecureNote(bank), ItemDraft::SecureNote(code)) = (&bank.draft, &code.draft)
    else {
        panic!()
    };
    assert_eq!(bank.custom_fields[0].value, "DE00");
    assert_eq!(bank.custom_fields[1].value, "0123");
    assert_eq!(bank.custom_fields[1].field_type, CustomFieldKind::Password);
    assert_eq!(code.custom_fields[0].value, "steam://example");
    assert_eq!(code.custom_fields[0].field_type, CustomFieldKind::Password);
}

#[test]
fn a_quoted_empty_cell_is_a_record_not_a_blank_line() {
    let input = b"Title,URL,Username,Password\nSite,https://example.test,jo,pw\n\"\"\n";
    assert_eq!(
        open(Safari, "test.csv", input).unwrap_err().0,
        Error::CsvRowColumnMismatch
    );
}

#[test]
fn bitwarden_password_exports_accept_equivalent_json_escapes() {
    let file = include_str!("fixtures/pbkdf2.json");
    let other = file.replace('/', r"\/").replace('+', r"\u002B");
    let expected = bitwarden_password::open(file.as_bytes(), "fixture").unwrap();
    let actual = bitwarden_password::open(other.as_bytes(), "fixture").unwrap();
    assert_eq!(actual.as_slice(), expected.as_slice());
}

mod password_exports {
    use super::bitwarden_password::{open, Error::*};
    const PBKDF2: &str = include_str!("fixtures/pbkdf2.json");
    const ARGON: &str = include_str!("fixtures/argon2id.json");

    #[test]
    fn both_password_protected_exports_open() {
        for export in [PBKDF2, ARGON] {
            let json = open(export.as_bytes(), "fixture").unwrap();
            assert!(std::str::from_utf8(&json)
                .unwrap()
                .contains("Example account"));
        }
    }

    #[test]
    fn validates_both_tags_and_resource_bounds() {
        assert_eq!(open(PBKDF2.as_bytes(), "wrong"), Err(UnlockFailed));
        let mut data: serde_json::Value = serde_json::from_str(PBKDF2).unwrap();
        let mut value = data["data"].as_str().unwrap().to_string();
        value.replace_range(2..4, "AA");
        data["data"] = value.into();
        assert_eq!(
            open(&serde_json::to_vec(&data).unwrap(), "fixture"),
            Err(Damaged)
        );
        assert_eq!(
            open(
                ARGON
                    .replace("\"kdfMemory\": 16", "\"kdfMemory\": 99999")
                    .as_bytes(),
                "fixture"
            ),
            Err(Limit)
        );
    }
}

#[test]
fn large_bittery_files_stay_in_the_archive_and_keep_their_content_type() {
    let root = json!({"vaults":[{"name":"Personal","id":"p"}],"items":[{"vaultId":"p","category":"login",
        "data":{"title":"Sign in"},"attachments":[
            {"filename":"one.pdf","contentType":"application/pdf","path":"files/1"},
            {"filename":"two.pdf","contentType":"application/pdf","path":"files/2"}]}]});
    let large = vec![42; 17 * MIB];
    let bytes = zip(&[
        ("export.json", root.to_string().as_bytes()),
        ("files/1", &large),
        ("files/2", &large),
    ]);
    let (vaults, warnings) = preview(BitteryBttrx, "own.bttrx", &bytes);
    assert!(warnings.is_empty());
    assert_eq!(vaults[0].files.len(), 2);
    for file in &vaults[0].files {
        assert_eq!(file.content_type, "application/pdf");
        let ImportFileSource::Archive {
            size,
            length,
            offset,
            deflated,
        } = file.source
        else {
            panic!()
        };
        assert_eq!(size as usize, large.len());
        assert!(deflated && length < size);
        assert!(((offset + length) as usize) <= bytes.len());
    }
}

#[test]
fn an_authenticator_link_keeps_its_label_and_settings_or_stays_in_a_hidden_field() {
    let csv = "Title,URL,Username,Password,Notes,OTPAuth
Valid,,,,,otpauth://totp/Service:user@test.com?secret=JBSWY3DPEHPK3PXP&issuer=Service&algorithm=SHA256&digits=8&period=60
Missing,,,,,otpauth://totp/a?issuer=b
Wrong,,,,,https://example.com/totp?secret=AB";
    let (vaults, warnings) = preview(Safari, "apple.csv", csv.as_bytes());
    let login = login_named(&vaults, "Valid");
    assert_eq!(login.totp_secret.as_deref(), Some("JBSWY3DPEHPK3PXP"));
    assert_eq!(login.totp_issuer.as_deref(), Some("Service"));
    assert_eq!(login.totp_account_name.as_deref(), Some("user@test.com"));
    assert_eq!(login.totp_algorithm, Some(TotpAlgorithm::Sha256));
    assert_eq!(login.totp_digits, Some(TotpDigits::Eight));
    assert_eq!(login.totp_period, Some(60));
    assert_eq!(warnings, [Warning::TotpKeptInField; 2]);
    for title in ["Missing", "Wrong"] {
        let login = login_named(&vaults, title);
        assert!(login.totp_secret.is_none());
        assert_eq!(login.custom_fields[0].field_type, CustomFieldKind::Password);
    }
}

#[test]
fn csv_header_errors_never_repeat_input_cells() {
    for row in [
        "site,address,user,PRIVATE_MARKER",
        "site,address,PRIVATE_MARKER,PRIVATE_MARKER",
    ] {
        let Failure(code, params) = open(Safari, "apple.csv", row.as_bytes()).unwrap_err();
        assert!(matches!(
            code,
            Error::CsvUnknownHeaderVariant | Error::CsvDuplicateHeader
        ));
        assert!(!serde_json::to_string(&params)
            .unwrap()
            .contains("PRIVATE_MARKER"));
    }
}

#[test]
fn one_password_keeps_passwords_that_look_like_otp_and_skips_ssh_key_material() {
    let root = json!({"items":[
        {"categoryUuid":"001","title":"Site","details":{"loginFields":[
            {"type":"P","designation":"password","name":"otp_password","value":"summer time"}]}},
        {"categoryUuid":"001","title":"Spaces","details":{"password":"   "}},
        {"categoryUuid":"001","title":"Server","details":{"sections":[{"fields":[
            {"title":"Key","value":{"sshKey":{"privateKey":"PRIVATE_MARKER"}}},
            {"title":"Other","value":{"string":"keep"}}]}]}}
    ]});
    let data = zip(&[("export.data", root.to_string().as_bytes())]);
    let (vaults, warnings) = preview(OnePasswordArchive, "test.1pux", &data);
    assert!(!serde_json::to_string(&vaults)
        .unwrap()
        .contains("PRIVATE_MARKER"));
    assert_eq!(warnings, [Warning::SshKeysSkipped]);
    assert_eq!(
        login_named(&vaults, "Server").custom_fields[0].value,
        "keep"
    );
    let site = login_named(&vaults, "Site");
    assert_eq!(site.password.as_deref(), Some("summer time"));
    assert!(site.totp_secret.is_none());
    assert_eq!(
        login_named(&vaults, "Spaces").password.as_deref(),
        Some("   ")
    );
}

#[test]
fn a_shared_1pux_file_is_available_to_each_document() {
    let document = json!({"categoryUuid":"006", "title":"Document",
        "details":{"documentAttributes":{"documentId":"d","fileName":"note"}}});
    let root = json!({"items":[document, document]});
    let data = zip(&[
        ("export.data", root.to_string().as_bytes()),
        ("files/d___note", b"shared"),
    ]);
    let (vaults, warnings) = preview(OnePasswordArchive, "test.1pux", &data);
    assert!(warnings.is_empty());
    assert_eq!(vaults[0].items.len(), 2);
    assert_eq!(vaults[0].files.len(), 2);
    assert_eq!(vaults[0].files[1].item, 1);
}

#[test]
fn dashlane_retains_both_the_payment_label_and_the_account_name() {
    let csv=b"type,account_name,account_holder,cc_number,code,expiration_month,expiration_year,routing_number,account_number,country,issuing_bank,name\nbank,Payroll,Ada,,,,,,,,,Office";
    let (vaults, _) = preview(Dashlane, "payments.csv", csv);
    let ItemDraft::SecureNote(note) = &vaults[0].items[0].draft else {
        panic!()
    };
    assert_eq!(note.title, "Office");
    assert!(note.custom_fields.iter().any(|f| f.value == "Payroll"));
}

#[test]
fn an_oversized_file_does_not_take_away_its_1pux_login() {
    let root = json!({"items":[{"categoryUuid":"001","title":"Site",
        "details":{"files":[{"documentId":"d","fileName":"note"}]}}]});
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("export.data", SimpleFileOptions::default())
        .unwrap();
    zip.write_all(root.to_string().as_bytes()).unwrap();
    zip.start_file("files/d___note", SimpleFileOptions::default())
        .unwrap();
    std::io::copy(
        &mut std::io::Read::take(std::io::repeat(0), MAX_FILE as u64 + 1),
        &mut zip,
    )
    .unwrap();
    let data = zip.finish().unwrap().into_inner();
    let (vaults, warnings) = preview(OnePasswordArchive, "test.1pux", &data);
    assert_eq!(warnings, [Warning::AttachmentsSkipped]);
    assert!(vaults[0].files.is_empty());
    assert_eq!(login_named(&vaults, "Site").title, "Site");
}

#[test]
fn explicit_1pux_username_precedes_remember_me_and_vaults_are_distinct_per_account() {
    let vault = json!({"attrs":{"uuid":"same"},"items":[{"categoryUuid":"001","title":"Test","details":{"loginFields":[
        {"name":"login[remember]","value":"on"},
        {"name":"login","designation":"username","value":"Ada"}]}}]});
    let data = zip(&[(
        "export.data",
        json!({"accounts":[{"vaults":[vault]},{"vaults":[vault]}]})
            .to_string()
            .as_bytes(),
    )]);
    let (vaults, _) = preview(OnePasswordArchive, "test.1pux", &data);
    assert_eq!(vaults.len(), 2);
    assert_ne!(vaults[0].id, vaults[1].id);
    assert_eq!(
        login_named(&vaults, "Test").username.as_deref(),
        Some("Ada")
    );
}

#[test]
fn an_unreadable_expiry_is_kept_and_a_missing_item_type_is_not_a_folder() {
    let csv = include_str!("fixtures/providers/nordpass.csv").replace("01 / 31", "13 / 31");
    let (vaults, _) = preview(Nordpass, "n.csv", csv.as_bytes());
    let ItemDraft::CreditCard(card) = &vaults[0].items[1].draft else {
        panic!()
    };
    assert!(card.custom_fields.iter().any(|f| f.value == "13 / 31"));
    let missing = csv.replace(",password,\"", ",,\"");
    assert_eq!(
        open(Nordpass, "n.csv", missing.as_bytes()).unwrap_err().0,
        Error::ImportDamaged
    );

    let data = json!({"encrypted":false,"items":[{"name":"Card","type":3,"card":{"expMonth":"oops","expYear":"31"}}]});
    let (vaults, _) = preview(Bitwarden, "b.json", data.to_string().as_bytes());
    let ItemDraft::CreditCard(card) = &vaults[0].items[0].draft else {
        panic!()
    };
    assert!(card.custom_fields.iter().any(|f| f.value == "oops"));
    assert!(card.custom_fields.iter().any(|f| f.value == "31"));
}

/// A few bytes in the file can name a long name again. What comes out of it has one limit for every format.
#[test]
fn a_small_file_does_not_become_a_large_preview() {
    let long = "x".repeat(MIB);
    let many = |entry: Value, count: usize| Value::from(vec![entry; count]);
    let collection = |id: &str| json!({"id": id, "name": long});
    let several = json!({"encrypted": false, "collections": [collection("a"), collection("b")],
        "items": many(json!({"type": 1, "name": "Site", "collectionIds": ["a", "b"]}), 1_000)});
    let broken = |vault: Value| {
        let root = json!({"accounts": [{"vaults": [vault]}]});
        zip(&[("export.data", root.to_string().as_bytes())])
    };
    let one_password = broken(json!({"name": long, "items": many(json!(0), 1_000)}));
    let keepassxc = {
        let head = "\"Group\",\"Title\",\"Username\",\"Password\",\"URL\",\"Notes\",\"TOTP\",\"Icon\",\"Last Modified\",\"Created\"";
        let row = "\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"0\",\"\",\"\"\n".repeat(80_000);
        format!("{head}\n{row}")
    };
    for (format, name, bytes) in [
        (Bitwarden, "b.json", several.to_string().into_bytes()),
        (OnePasswordArchive, "o.1pux", one_password),
        (Keepassxc, "k.csv", keepassxc.into_bytes()),
    ] {
        assert!(bytes.len() < MAX_INPUT);
        let result = open(format, name, &bytes);
        assert_eq!(result, Err(Error::ImportLimit.into()), "{format:?}");
    }

    // The same collection twice is one, and a long ID is not repeated by each field.
    let again = json!({"encrypted": false, "collections": [collection("a"), collection("b")],
        "items": [{"type": 1, "name": "Site", "id": long, "collectionIds": vec!["b"; 100_000],
            "fields": many(json!({"name": "n", "value": "v", "type": 0}), 1_000)}]});
    let (vaults, warnings) = preview(Bitwarden, "b.json", again.to_string().as_bytes());
    assert!(warnings.is_empty());
    let site = login_named(&vaults, "Site");
    assert!(site.custom_fields.iter().all(|field| field.id.len() < 64));
}
