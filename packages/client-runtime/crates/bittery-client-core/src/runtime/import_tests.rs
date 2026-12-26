//! What an Import refuses before it accepts anything, and that all it accepts arrives.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::{ImportItemDraft, ItemDraft, OperationResolution};

const VAULT: &str = "vault-home";

async fn device() -> TestRuntime {
    let server = TestServer::new();
    server.add_vault(VAULT, Holds::AsOwner);
    TestRuntime::start(&server).await
}

fn import_drafts(drafts: Vec<ItemDraft>) -> RuntimeRequest {
    let item = |draft| ImportItemDraft {
        sealed_passkeys: None,
        draft,
        favorite: false,
    };
    RuntimeRequest::ImportItems {
        reservation: None,
        account_id: account(),
        vault_id: VAULT.into(),
        items: drafts.into_iter().map(item).collect(),
    }
}

fn login_with_notes(bytes: usize) -> ItemDraft {
    let mut draft = login("Large");
    let ItemDraft::Login(login) = &mut draft else {
        unreachable!()
    };
    login.notes = Some("n".repeat(bytes));
    draft
}

/// Every number also stands on the other side of the wire.
#[test]
fn the_import_limits_are_those_of_the_server() {
    assert_eq!(import::SERVER_IMPORT_BODY_BYTES, 16 * 1024 * 1024);
    assert_eq!(import::MAX_IMPORT_REQUEST_BYTES, 15 * 1024 * 1024);
    assert_eq!(import::MAX_IMPORT_ITEMS, 200);
    let contract: serde_json::Value =
        serde_json::from_str(include_str!("../../../../../api-contract/openapi.v1.json")).unwrap();
    let item = &contract["components"]["schemas"]["BulkImportItemInput"];
    let published = item["properties"]["encryptedData"]["maxLength"].as_u64();
    assert_eq!(published, Some(create::SERVER_ITEM_CIPHERTEXT_BYTES as u64));
}

#[tokio::test]
async fn a_batch_that_the_server_would_refuse_is_never_accepted() {
    let device = device().await;
    for too_much in [
        vec![login("Small"); 201],
        // Each of them fits, but not all together.
        vec![login_with_notes(600 * 1024); 20],
        vec![login("Small"), login_with_notes(1024 * 1024)],
    ] {
        let refused = device.request(import_drafts(too_much)).await.unwrap_err();
        assert_eq!(refused.code, RuntimeErrorCode::SizeRejected);
    }
    assert!(device.operations().is_empty());

    device.accept(import_drafts(vec![login("Small")])).await;
    device.deliver().await;
    assert_eq!(device.server.contents().len(), 1);
}

#[tokio::test]
async fn every_kind_of_item_can_be_imported() {
    let device = device().await;
    let drafts: Vec<_> = create_tests::item_category_cases()
        .into_iter()
        .map(|(draft, _, _)| draft)
        .collect();

    let accepted = device.accept(import_drafts(drafts.clone())).await;
    device.wait_a_while().await;

    for (item_id, draft) in accepted.item_ids.iter().zip(&drafts) {
        let shown = device.item(item_id).unwrap();
        let mut expected = crate::PublicItemDraft::from(draft);
        assert_eq!(shown.has_totp, expected.hide_totp_key());
        assert_eq!(shown.data, expected);
    }
}

#[tokio::test]
async fn an_empty_import_is_answered_like_any_other() {
    let device = device().await;

    let accepted = device.accept(import_drafts(Vec::new())).await;
    device.deliver().await;

    assert_eq!(
        device.resolution(&accepted.operation_id),
        OperationResolution::Applied
    );
    assert_eq!(device.operations()[0].imported_count, Some(0));
}

#[tokio::test]
async fn without_a_local_operation_the_whole_reservation_matters() {
    use crate::protocol::ImportBatchAction::{Follow, Send, Unclear};

    let device = device().await;
    let plan = |reservation| RuntimeRequest::PlanImportBatch {
        account_id: account(),
        count: 2,
        reservation,
    };
    let RuntimeResponse::ImportBatchPlanned {
        action: Send,
        item_ids,
        reservation,
        ..
    } = device.request(plan(None)).await.unwrap()
    else {
        panic!()
    };

    // No receipt on this Device. The first Item may already have been deleted.
    let resume = || device.request(plan(Some(reservation.clone())));
    device.server.add_item(VAULT, &item_ids[1], &login("Mail"));
    device.wait_a_while().await;
    assert!(matches!(
        resume().await.unwrap(),
        RuntimeResponse::ImportBatchPlanned {
            action: Unclear,
            ..
        }
    ));
    let mut batch = import_drafts(vec![login("Calendar"), login("Mail")]);
    let RuntimeRequest::ImportItems {
        reservation: token, ..
    } = &mut batch
    else {
        unreachable!()
    };
    *token = Some(reservation.clone());
    assert!(device.request(batch).await.is_err());
    assert!(device.operations().is_empty());

    device
        .server
        .add_item(VAULT, &item_ids[0], &login("Calendar"));
    device.wait_a_while().await;
    assert!(matches!(
        resume().await.unwrap(),
        RuntimeResponse::ImportBatchPlanned { action: Follow, .. }
    ));
}
