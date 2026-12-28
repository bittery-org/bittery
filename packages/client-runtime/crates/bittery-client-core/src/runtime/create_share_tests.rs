//! A share link through the public request, against a Server that decides one time per Operation ID.
use super::create::item_plaintext;
use super::create_tests::item_category_cases;
use super::operation_fixtures::{
    existing_item_of, seeded_with, seeded_with_share_item, Fault, Harness, USER,
};
use super::*;
use crate::server_contract::ShareLinkAccessMode;
use crate::{
    open_shared_item,
    test_fixtures::{personal_vault, TEST_VAULT_ID},
};
use crate::{CreateShareDraft, ShareExpiration};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use bittery_crypto_core::encrypt;
use serde_json::Value;
use sha2::Digest;

async fn create(harness: &Harness) -> Result<RuntimeResponse, RuntimeError> {
    let draft = CreateShareDraft {
        access_mode: ShareLinkAccessMode::EmailRestricted,
        expires_in: ShareExpiration::SevenDays,
        is_one_time_use: true,
        allowed_email: Some("reader@example.test".into()),
        show_sender_name: false,
        include_one_time_secret: false,
    };
    create_with(harness, draft).await
}

async fn create_with(
    harness: &Harness,
    draft: CreateShareDraft,
) -> Result<RuntimeResponse, RuntimeError> {
    harness
        .runtime
        .request(
            RuntimeRequest::CreateShare {
                account_id: harness.account_id.clone(),
                item_id: "item-existing".into(),
                draft,
            },
            RequestCancellation::new(),
        )
        .await
}

/// Every request that asked for a link, as the Server saw it.
fn sent(harness: &Harness) -> Vec<(String, Value)> {
    let requests = harness.server.requests.lock().unwrap();
    requests
        .iter()
        .filter(|request| request.url.ends_with("/share-links"))
        .map(|request| {
            (
                request.header("idempotency-key").unwrap().to_owned(),
                serde_json::from_slice(&request.body).unwrap(),
            )
        })
        .collect()
}

fn link(response: RuntimeResponse) -> crate::CreatedShareLink {
    match response {
        RuntimeResponse::ShareLinkCreated { item_id, link, .. } => {
            assert_eq!(item_id, "item-existing");
            link
        }
        other => panic!("expected a share link, got {other:?}"),
    }
}

/// What the person who gets the link does: the token finds the row, and the key opens it.
fn open(url: &str, body: &Value) -> Value {
    let (page, key) = url.split_once('#').unwrap();
    let token = page.rsplit('/').next().unwrap();
    assert_eq!(token.len(), 32);
    assert!(token.bytes().all(|byte| byte.is_ascii_alphanumeric()));
    assert_eq!(
        body["tokenHash"],
        hex::encode(sha2::Sha256::digest(token.as_bytes()))
    );
    let text = |name: &str| body[name].as_str().unwrap().to_owned();
    let item = open_shared_item(key, text("encryptedItemData"), text("encryptionIv")).unwrap();
    serde_json::from_str(&item).unwrap()
}

#[tokio::test]
async fn a_link_opens_each_kind_of_item_with_everything_that_was_shared() {
    for (draft, _, category) in item_category_cases() {
        let mut expected: Value = serde_json::from_str(&item_plaintext(&draft).unwrap()).unwrap();
        for local in ["passwordHistory", "passkeys", "tags", "linkedItemId"] {
            expected.as_object_mut().unwrap().remove(local);
        }
        let is_authenticator = category == crate::replica::AuthorityItemCategory::Totp;
        let harness = seeded_with(
            false,
            vec![personal_vault(TEST_VAULT_ID, USER)],
            vec![existing_item_of(&draft, category)],
        )
        .await;

        let shared = async |include_one_time_secret| {
            let draft = CreateShareDraft {
                access_mode: ShareLinkAccessMode::Anyone,
                expires_in: ShareExpiration::OneDay,
                is_one_time_use: false,
                allowed_email: None,
                show_sender_name: true,
                include_one_time_secret,
            };
            create_with(&harness, draft).await.unwrap()
        };
        let link = link(shared(true).await);

        let body = &sent(&harness)[0].1;
        assert_eq!(body["showSenderName"], true);
        let mut item = open(&link.share_url, body);
        item.as_object_mut().unwrap().remove("category").unwrap();
        assert_eq!(item, expected);

        // Nobody chose to share the one-time code.
        let without = shared(false).await;
        if is_authenticator {
            let reason = crate::ShareRefusal::NothingToShare;
            assert_eq!(without, RuntimeResponse::ShareLinkRefused { reason });
            assert_eq!(sent(&harness).len(), 1);
            continue;
        }
        let link = self::link(without);
        let mut item = open(&link.share_url, &sent(&harness)[1].1);
        item.as_object_mut().unwrap().remove("category").unwrap();
        let secret = expected["totpSecret"].as_str();
        assert!(secret.is_none_or(|secret| !item.to_string().contains(secret)));
        let fields = expected.as_object_mut().unwrap();
        fields.retain(|field, _| !field.starts_with("totp"));
        assert_eq!(item, expected);
    }
}

#[test]
fn a_link_that_does_not_open_never_says_why() {
    let key = [7; 32];
    let share_key = BASE64.encode(key);
    let open = |share_key: &str, content: &str| {
        let sealed = encrypt(content, &key).unwrap();
        open_shared_item(share_key, sealed.ciphertext, sealed.iv)
    };
    let item = r#"{"title":"Mail","category":"login"}"#;
    assert_eq!(*open(&share_key, item).unwrap(), item);

    for wrong in [
        "",
        "no key",
        &BASE64.encode([8; 32]),
        &BASE64.encode([7; 16]),
    ] {
        assert!(open(wrong, item).is_none());
    }
    for unknown in [
        "",
        "[]",
        r#"{"title":"Mail"}"#,
        r#"{"category":"login"}"#,
        r#"{"title":"Mail","category":"boat"}"#,
        r#"{"title":"Mail","category":"login","password":1}"#,
        r#"{"title":"Mail","category":"login","surprise":"x"}"#,
    ] {
        assert!(open(&share_key, unknown).is_none(), "{unknown}");
    }
    let sealed = encrypt(item, &key).unwrap();
    let mut changed = BASE64.decode(&sealed.ciphertext).unwrap();
    changed[0] ^= 1;
    assert!(open_shared_item(&share_key, BASE64.encode(changed), sealed.iv).is_none());
}

#[tokio::test]
async fn a_share_link_is_returned_at_once_and_only_its_holder_can_open_the_item() {
    let harness = seeded_with_share_item(false).await;
    let before = harness.runtime.replica.snapshot(&harness.account_id);

    let link = link(create(&harness).await.unwrap());

    let sent = sent(&harness);
    let [(_, body)] = sent.as_slice() else {
        panic!("one request creates one link");
    };
    let item = open(&link.share_url, body);
    assert_eq!(item["category"], "login");
    for local in ["passwordHistory", "passkeys", "tags", "linkedItemId"] {
        assert!(item.get(local).is_none(), "{local} left the Device");
    }
    assert_eq!(body["accessMode"], "email-restricted");
    assert_eq!(body["allowedEmail"], "reader@example.test");
    assert_eq!(body["isOneTimeUse"], true);

    // The Server and this Device keep neither the token nor the key.
    // The key can have a slash in it, so only what stands in front of it is a path.
    let (path, key) = link.share_url.split_once('#').unwrap();
    let token = path.rsplit('/').next().unwrap();
    assert_eq!((token.len(), key.len()), (32, 44));
    for part in [token, key] {
        assert!(!body.to_string().contains(part));
        assert!(!format!("{link:?}").contains(part));
    }
    assert_eq!(
        harness.runtime.replica.snapshot(&harness.account_id),
        before,
        "a share link leaves no trace in the Replica"
    );
}

#[tokio::test]
async fn a_lost_answer_is_asked_for_again_and_there_is_one_link() {
    let harness = seeded_with_share_item(false).await;
    harness.server.lose_next_response();

    let link = link(create(&harness).await.unwrap());

    let sent = sent(&harness);
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0], sent[1], "the same Operation with the same bytes");
    let on_server = harness.server.created_share_links.lock().unwrap().clone();
    assert_eq!(on_server.len(), 1);
    open(&link.share_url, &sent[0].1);
}

#[tokio::test]
async fn without_any_answer_the_outcome_is_unknown_and_nothing_waits() {
    let harness = seeded_with_share_item(false).await;
    harness.server.script([
        Fault::NetworkFailure,
        Fault::NetworkFailure,
        Fault::NetworkFailure,
    ]);

    let error = create(&harness).await.unwrap_err();

    assert_eq!(error.code, RuntimeErrorCode::OutcomeUnknown);
    assert_eq!(sent(&harness).len(), 3);
    assert!(harness.operation().is_none());
    // The next one is another link.
    link(create(&harness).await.unwrap());
    let sent = sent(&harness);
    assert_ne!(sent[2].0, sent[3].0);
}

#[tokio::test]
async fn a_refusal_says_why() {
    for (code, reason) in [
        ("vault_read_only", crate::ShareRefusal::ReadOnly),
        ("item_not_found", crate::ShareRefusal::ItemMissing),
    ] {
        let harness = seeded_with_share_item(false).await;
        harness.server.rejections.lock().unwrap().push_back(code);
        assert_eq!(
            create(&harness).await.unwrap(),
            RuntimeResponse::ShareLinkRefused { reason }
        );
    }
}

#[tokio::test]
async fn invalid_access_controls_and_a_locked_account_never_reach_the_server() {
    let harness = seeded_with_share_item(false).await;
    for (access_mode, allowed_email) in [
        (ShareLinkAccessMode::Anyone, Some("reader@example.test")),
        (ShareLinkAccessMode::EmailRestricted, None),
        (
            ShareLinkAccessMode::EmailRestricted,
            Some("reader@extra@example.test"),
        ),
    ] {
        let draft = CreateShareDraft {
            access_mode,
            expires_in: ShareExpiration::OneDay,
            is_one_time_use: false,
            allowed_email: allowed_email.map(str::to_owned),
            show_sender_name: false,
            include_one_time_secret: false,
        };
        let error = create_with(&harness, draft).await.unwrap_err();
        assert_eq!(error.code, RuntimeErrorCode::InvariantViolation);
    }
    harness.runtime.lock(&harness.account_id).await.unwrap();
    let error = create(&harness).await.unwrap_err();
    assert_eq!(error.code, RuntimeErrorCode::AuthenticationRequired);
    assert_eq!(harness.server.shares(), 0);
}

#[tokio::test]
async fn the_administrator_closing_links_is_a_refusal_and_not_a_sign_in_failure() {
    let harness = seeded_with_share_item(false).await;
    harness.server.reject_next("SHARE_LINKS_DISABLED");
    let refusal = create(&harness).await.unwrap_err();
    assert_eq!(refusal.code, RuntimeErrorCode::AccessDenied);
    let problem = refusal.team_page_problem.expect("a typed Server refusal");
    assert_eq!(
        problem.code,
        crate::server_contract::ErrorCode::ShareLinksDisabled
    );
    assert_eq!(sent(&harness).len(), 1);
    assert!(harness
        .server
        .created_share_links
        .lock()
        .unwrap()
        .is_empty());
}

/// An import keeps a second key, or one that Bittery cannot use, in a field of its own.
#[tokio::test]
async fn a_key_in_a_custom_field_is_shared_only_with_the_one_time_code() {
    let field = |label: &str, value: &str| crate::CustomField {
        id: label.into(),
        label: label.into(),
        value: value.into(),
        field_type: crate::CustomFieldKind::Password,
    };
    let mut draft = super::test_runtime::login("Shop");
    if let crate::ItemDraft::Login(login) = &mut draft {
        login.custom_fields = vec![
            field("Customer", "4711"),
            field("Second", " OTPAUTH://totp/Shop:me?secret=JBSWY3DPEHPK3PXP"),
            field(
                "TOTP",
                "otpauth://hotp/Shop:me?secret=JBSWY3DPEHPK3PXP&counter=1",
            ),
            field("Game", "steam://JBSWY3DPEHPK3PXP"),
            field("Website", "https://totp.example"),
        ];
    }
    let item = existing_item_of(&draft, crate::replica::AuthorityItemCategory::Login);
    let harness = seeded_with(false, vec![personal_vault(TEST_VAULT_ID, USER)], vec![item]).await;
    for (include_one_time_secret, expected) in [
        (false, vec!["Customer", "Website"]),
        (true, vec!["Customer", "Second", "TOTP", "Game", "Website"]),
    ] {
        let draft = CreateShareDraft {
            access_mode: ShareLinkAccessMode::Anyone,
            expires_in: ShareExpiration::OneDay,
            is_one_time_use: false,
            allowed_email: None,
            show_sender_name: false,
            include_one_time_secret,
        };
        let link = link(create_with(&harness, draft).await.unwrap());
        let item = open(&link.share_url, &sent(&harness).last().unwrap().1);
        let fields = item["customFields"].as_array().unwrap().iter();
        let labels: Vec<_> = fields.map(|it| it["label"].as_str().unwrap()).collect();
        assert_eq!(labels, expected);
    }
}
