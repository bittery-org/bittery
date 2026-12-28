//! The files of an Item, from the request of a person to what they and the Server have afterwards.
use super::test_files::{chosen, Answer as Upload, Objects, Saved};
use super::test_runtime::*;
use super::test_server::*;
use super::*;

const HOME: &str = "vault-home";
const CONTENT: &[u8] = b"what the file says, and a little more so that it takes several parts";

/// `bank` has the file `notes.txt`.
async fn device() -> (TestRuntime, Arc<Objects>) {
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    server.add_item(HOME, "bank", &login("Bank"));
    server.add_file("bank");
    let device = TestRuntime::start(&server).await;
    let storage = Objects::holding("file", stored_file(HOME));
    device
        .runtime
        .install_object_storage(Arc::new(storage.clone()));
    (device, storage)
}

fn download(attachment_id: &str) -> RuntimeRequest {
    RuntimeRequest::DownloadAttachment {
        account_id: account(),
        attachment_id: attachment_id.into(),
    }
}

fn rename(name: &str) -> RuntimeRequest {
    RuntimeRequest::RenameAttachment {
        account_id: account(),
        attachment_id: "file".into(),
        name: name.into(),
        vault_id: None,
    }
}

fn delete() -> RuntimeRequest {
    RuntimeRequest::DeleteAttachment {
        account_id: account(),
        attachment_id: "file".into(),
        vault_id: None,
    }
}

fn names(device: &TestRuntime) -> Vec<String> {
    let files = device.item("bank").unwrap().attachments;
    files.into_iter().map(|file| file.name).collect()
}

fn code<T: std::fmt::Debug>(result: Result<T, RuntimeError>) -> RuntimeErrorCode {
    result.unwrap_err().code
}

/// How many requests of this kind the Server got.
fn sent(device: &TestRuntime, method: &str, path: &str) -> usize {
    let state = device.server.state();
    let received = state.received.iter();
    let sent = received.filter(|sent| sent.method == method && sent.path.ends_with(path));
    sent.count()
}

#[tokio::test]
async fn an_uploaded_file_can_be_downloaded_again_and_never_leaves_the_device_in_the_clear() {
    let (device, storage) = device().await;

    let RuntimeResponse::AttachmentUploaded { attachment_id, .. } =
        device.upload("bank", CONTENT).await.unwrap()
    else {
        panic!("an upload names its file")
    };

    assert_eq!(names(&device), ["notes.txt", "report.txt"]);
    let encrypted = storage.stored.lock().unwrap()[&attachment_id].clone();
    for part in [CONTENT, b"what the file"] {
        assert!(!encrypted.windows(part.len()).any(|bytes| bytes == part));
    }
    let requests = format!("{:?}", device.server.state().received);
    assert!(!requests.contains("report.txt") && !requests.contains("text/plain"));

    let saved = Saved::default();
    device
        .request_with(download(&attachment_id), saved.target())
        .await
        .unwrap();
    assert_eq!(saved.file().unwrap(), CONTENT);
}

#[tokio::test]
async fn a_file_that_is_shorter_or_longer_than_it_said_is_not_stored() {
    let (device, storage) = device().await;
    for actual in [&CONTENT[..10], b"", &[CONTENT, CONTENT].concat()[..]] {
        let request = upload("bank", CONTENT);
        let refused = device.request_with(request, chosen(actual)).await;
        assert_eq!(code(refused), RuntimeErrorCode::SizeRejected);
    }
    let missing = device.request_with(upload("bank", CONTENT), None).await;
    assert_eq!(code(missing), RuntimeErrorCode::SourceFailure);
    assert_eq!(names(&device), ["notes.txt"]);
    assert_eq!(sent(&device, "POST", "/items/bank/attachments"), 0);
    assert_eq!(storage.running.load(Ordering::SeqCst), 0);
}

/// The person hears it before anything is read or sent.
#[tokio::test]
async fn a_file_that_no_server_takes_is_refused_at_once() {
    let (device, storage) = device().await;
    let asked = device.server.state().received.len();
    let refusal = async |bytes: u64| {
        let mut request = upload("bank", CONTENT);
        let RuntimeRequest::UploadAttachment { file_size, .. } = &mut request else {
            unreachable!("this is an upload")
        };
        *file_size = bytes;
        code(device.request_with(request, chosen(CONTENT)).await)
    };
    let most = 100 * 1024 * 1024;
    for offline in [false, true] {
        device.server.state().offline = offline;
        assert_eq!(refusal(most + 1).await, RuntimeErrorCode::FileTooLarge);
    }
    device.server.state().offline = false;
    assert_eq!(device.server.state().received.len(), asked);

    // This size is allowed, and only the file is shorter.
    assert_eq!(refusal(most).await, RuntimeErrorCode::SizeRejected);
    assert!(device.server.state().received.len() > asked);
    assert_eq!(storage.stored.lock().unwrap().len(), 1);
}

/// Only the Server knows its limit, so the person has to hear the number from it.
#[tokio::test]
async fn whoever_has_no_room_left_hears_how_much_there_is() {
    let (device, storage) = device().await;
    device.server.state().reached_file_limit = Some(5_120);
    let refused = device.upload("bank", CONTENT).await.unwrap_err();
    assert_eq!(refused.code, RuntimeErrorCode::FileLimitReached);
    let limit = refused.team_page_problem.unwrap().limit_megabytes;
    assert_eq!(limit, Some(5_120));
    assert_eq!(storage.uploads.load(Ordering::SeqCst), 0);
    assert_eq!(names(&device), ["notes.txt"]);
}

/// Without an answer the file may have arrived, so the Server decides whether it has one.
#[tokio::test]
async fn an_uncertain_upload_counts_when_the_server_has_it_and_a_refused_one_never() {
    let (device, storage) = device().await;
    *storage.answer.lock().unwrap() = Upload::IsNotHeard;
    device.upload("bank", CONTENT).await.unwrap();
    assert_eq!(storage.uploads.load(Ordering::SeqCst), 1);
    assert_eq!(names(&device).len(), 2);

    *storage.answer.lock().unwrap() = Upload::Refuses;
    let refused = device.upload("bank", CONTENT).await;
    assert_eq!(code(refused), RuntimeErrorCode::RetryableTransport);
    assert_eq!(names(&device).len(), 2);
    assert_eq!(sent(&device, "POST", "/items/bank/attachments"), 1);
}

/// The Server has confirmed the file, and only the look at its Item gets no answer.
#[tokio::test]
async fn a_file_that_the_server_has_counts_without_a_last_look() {
    let (device, _) = device().await;
    let look = "GET /api/v1/items/bank".into();
    device.server.state().strange = Some((look, json_network_failure()));
    let uploaded = device.upload("bank", CONTENT).await;
    device.server.state().strange = None;
    uploaded.unwrap();
    device.wait_a_while().await;
    assert_eq!(names(&device), ["notes.txt", "report.txt"]);
}

#[tokio::test]
async fn a_damaged_download_is_never_handed_over() {
    let (device, storage) = device().await;
    let whole = stored_file(HOME);
    let mut changed = whole.clone();
    changed[20] ^= 1;
    let longer = [&whole[..], b"}"].concat();
    for damaged in [&changed[..], &whole[..whole.len() - 4], &longer, b""] {
        *storage.stored.lock().unwrap() = [("file".into(), damaged.to_vec())].into();
        let saved = Saved::default();

        let refused = device.request_with(download("file"), saved.target()).await;

        assert_eq!(code(refused), RuntimeErrorCode::RetryableTransport);
        assert!(saved.is_discarded());
    }
    let nowhere = device.request_with(download("file"), None).await;
    assert_eq!(code(nowhere), RuntimeErrorCode::SinkFailure);
}

#[tokio::test]
async fn whoever_gives_a_download_up_keeps_nothing_of_it() {
    let (device, _) = device().await;
    let gate = Arc::new(tokio::sync::Semaphore::new(1));
    let storage = Objects {
        gate: Some(gate),
        ..Objects::default()
    };
    let stored = Mutex::new([("file".to_owned(), stored_file(HOME))].into());
    let storage = Arc::new(Objects { stored, ..storage });
    device
        .runtime
        .install_object_storage(Arc::new(storage.clone()));
    let (saved, given_up) = (Saved::default(), RequestCancellation::new());
    let (request, target) = (download("file"), saved.target());
    let mut running = Box::pin(device.runtime.answer(
        request,
        target,
        given_up.clone(),
        |outcome| outcome,
    ));
    for _ in 0..100 {
        tokio::select! {
            biased;
            _ = &mut running => panic!("the storage takes its time"),
            () = tokio::task::yield_now() => {}
        }
    }
    assert_eq!(storage.running.load(Ordering::SeqCst), 1);

    given_up.cancel();

    assert_eq!(code(running.await), RuntimeErrorCode::Cancelled);
    assert_eq!(storage.running.load(Ordering::SeqCst), 0);
    assert!(saved.is_discarded());
}

#[tokio::test]
async fn a_lost_answer_to_a_rename_or_a_deletion_is_settled_by_looking() {
    for (request, left) in [(rename("renamed.txt"), 1), (delete(), 0)] {
        let (device, _) = device().await;
        device.server.state().lose_file_replies = 1;

        device.request(request).await.unwrap();

        let shown = names(&device);
        assert_eq!(shown.len(), left);
        assert!(shown.iter().all(|name| name == "renamed.txt"));
        let sent = sent(&device, "PATCH", "/file") + sent(&device, "DELETE", "/file");
        assert_eq!(sent, 1);
    }
}

#[tokio::test]
async fn a_rename_or_a_deletion_that_never_arrived_changes_nothing() {
    for request in [rename("renamed.txt"), delete()] {
        let (device, _) = device().await;
        device.server.state().strange = Some(("/attachments/file".into(), json_network_failure()));

        let failed = device.request(request).await;

        assert_eq!(code(failed), RuntimeErrorCode::RetryableTransport);
        assert_eq!(names(&device), ["notes.txt"]);
    }
}

/// A change that waits describes the Item as it was, with the files it had.
#[tokio::test]
async fn files_wait_for_a_change_that_is_still_to_be_sent() {
    let (device, _) = device().await;
    device.server.state().writes_fail = true;
    device.accept(device.edit("bank", "Renamed")).await;
    device.settle().await;
    for request in [upload("bank", CONTENT), rename("renamed.txt"), delete()] {
        let refused = device.request_with(request, chosen(CONTENT)).await;
        assert_eq!(code(refused), RuntimeErrorCode::RetryableTransport);
    }
    assert_eq!(sent(&device, "POST", "/attachment-uploads"), 0);
}

#[tokio::test]
async fn a_file_is_renamed_after_an_edit_that_was_still_waiting() {
    let (device, _) = device().await;
    device.accept(device.edit("bank", "Edited")).await;
    assert!(device.has_pending_work());
    device
        .request_with(rename("renamed.txt"), None)
        .await
        .unwrap();
    assert_eq!(names(&device), ["renamed.txt"]);
    assert_eq!(device.titles()[0].0, "Edited");
}

#[tokio::test]
async fn a_file_is_deleted_after_an_edit_that_was_still_waiting() {
    let (device, _) = device().await;
    device.accept(device.edit("bank", "Edited")).await;
    assert!(device.has_pending_work());
    device.request_with(delete(), None).await.unwrap();
    assert!(names(&device).is_empty());
    assert_eq!(device.titles()[0].0, "Edited");
}

/// Somebody chooses a file while they still fill in a new Item.
#[tokio::test]
async fn a_file_follows_the_new_item_it_was_chosen_for() {
    let (device, storage) = device().await;
    let item_id = device.accept(create(HOME, "Card")).await.item_ids.remove(0);
    assert!(device.has_pending_work());
    device.upload(&item_id, CONTENT).await.unwrap();

    let device = device.crash_and_restart().await;
    device.unlock().await;
    device.settle().await;
    let files = device.item(&item_id).unwrap().attachments;
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].name, "report.txt");
    assert_eq!(storage.uploads.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn without_a_connection_a_new_item_is_saved_and_its_file_is_not() {
    let (device, storage) = device().await;
    device.server.state().offline = true;
    let item_id = device.accept(create(HOME, "Card")).await.item_ids.remove(0);
    let refused = device.upload(&item_id, CONTENT).await;
    assert_eq!(code(refused), RuntimeErrorCode::RetryableTransport);

    device.server.change(|state| state.offline = false);
    device.deliver().await;
    assert!(device.item(&item_id).unwrap().attachments.is_empty());
    assert_eq!(storage.uploads.load(Ordering::SeqCst), 0);
    assert!(!device.everything_stored().await.contains("report.txt"));
}

/// A rename changes the version of its Item, so an edit in the same moment has to come after it.
#[tokio::test]
async fn an_edit_waits_for_the_answer_to_a_rename() {
    let (device, _) = device().await;
    device.server.state().stalled = Some("/attachments/file".into());
    let renaming = device.begin(rename("renamed.txt"), None);
    device.settle().await;
    let editing = device.begin(device.edit("bank", "Edited"), None);
    device.settle().await;
    assert!(!editing.is_finished());

    device.server.change(|state| state.stalled = None);
    renaming.await.unwrap().unwrap();
    editing.await.unwrap().unwrap();
    device.deliver().await;

    assert_eq!(names(&device), ["renamed.txt"]);
    assert_eq!(device.titles()[0].0, "Edited");
}

#[tokio::test]
async fn whoever_may_only_read_a_vault_changes_no_file() {
    let (device, _) = device().await;
    device.server.change(|state| {
        state.vaults[0].role = "read-only";
        state.event("vault_updated", "vault", HOME, Some(HOME));
    });
    device.settle().await;
    for request in [upload("bank", CONTENT), rename("renamed.txt"), delete()] {
        let refused = device.request_with(request, chosen(CONTENT)).await;
        assert_eq!(code(refused), RuntimeErrorCode::ReadOnly);
    }
}

#[tokio::test]
async fn an_import_retry_verifies_the_file_and_uses_each_match_only_once() {
    use crate::protocol::ImportUpload;
    use flate2::{write::DeflateEncoder, Compression};
    use std::io::Write;
    let (device, _) = device().await;
    let different = vec![b'x'; CONTENT.len()];
    device.upload("bank", &different).await.unwrap();
    let mut encoder = DeflateEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(CONTENT).unwrap();
    let compressed = encoder.finish().unwrap();
    let retry = |claimed_ids| {
        let mut request = upload("bank", &compressed);
        let RuntimeRequest::UploadAttachment {
            import_file,
            vault_id,
            ..
        } = &mut request
        else {
            unreachable!()
        };
        *vault_id = Some(HOME.into());
        *import_file = Some(ImportUpload {
            is_shared: false,
            claimed_ids,
            retry: true,
            deflated: true,
            size: CONTENT.len() as u32,
        });
        device.request_with(request, chosen(&compressed))
    };
    let RuntimeResponse::AttachmentUploaded { attachment_id, .. } = retry(vec![]).await.unwrap()
    else {
        panic!()
    };
    assert_eq!(names(&device).len(), 3);
    let saved = Saved::default();
    device
        .request_with(download(&attachment_id), saved.target())
        .await
        .unwrap();
    assert_eq!(saved.file().unwrap(), CONTENT);
    let RuntimeResponse::AttachmentUploaded {
        attachment_id: again,
        ..
    } = retry(vec![]).await.unwrap()
    else {
        panic!()
    };
    assert_eq!(attachment_id, again);
    assert_eq!(names(&device).len(), 3);
    retry(vec![attachment_id]).await.unwrap();
    assert_eq!(names(&device).len(), 4);
}

#[tokio::test]
async fn unavailable_storage_does_not_hold_an_import_forever() {
    let (device, storage) = device().await;
    device.server.state().strange = Some((
        "/attachment-uploads".into(),
        completed(500, &serde_json::json!({})),
    ));
    let mut request = upload("bank", CONTENT);
    let RuntimeRequest::UploadAttachment {
        import_file,
        vault_id,
        ..
    } = &mut request
    else {
        unreachable!()
    };
    *vault_id = Some(HOME.into());
    *import_file = Some(crate::protocol::ImportUpload {
        is_shared: false,
        claimed_ids: vec![],
        retry: false,
        deflated: false,
        size: CONTENT.len() as u32,
    });
    assert_eq!(
        code(device.request_with(request, chosen(CONTENT)).await),
        RuntimeErrorCode::NotApplied
    );
    assert_eq!(storage.uploads.load(Ordering::SeqCst), 0);
    assert_eq!(
        code(device.upload("bank", CONTENT).await),
        RuntimeErrorCode::RetryableTransport
    );
}

/// The Server says where a file is, and this Device would go there.
#[tokio::test]
async fn a_file_goes_to_no_place_that_only_this_device_can_reach() {
    let (device, storage) = device().await;
    for place in [
        "http://objects.example.test",
        "https://localhost:9000",
        "https://127.0.0.1",
        "https://192.168.1.1",
        "https://[::ffff:10.0.0.1]",
        "https://[fd00::1]",
        "https://router",
        "https://nas.fritz.box",
        "ftp://objects.example.test",
    ] {
        device.server.state().storage = place.into();
        let target = Saved::default();
        let refused = device.request_with(download("file"), target.target()).await;
        assert_eq!(
            code(refused),
            RuntimeErrorCode::InvariantViolation,
            "{place}"
        );
        let refused = device.upload("bank", CONTENT).await;
        assert_eq!(
            code(refused),
            RuntimeErrorCode::InvariantViolation,
            "{place}"
        );
    }
    assert_eq!(storage.uploads.load(Ordering::SeqCst), 0);

    device.server.state().storage = "https://files.example.test:9000".into();
    device.upload("bank", CONTENT).await.unwrap();
}
