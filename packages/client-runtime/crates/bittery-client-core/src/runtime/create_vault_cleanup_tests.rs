use super::*;
use crate::{
    replica::{CreateVaultOperationRecord, GuardedCommitPlan, PlanMutation},
    vault_image::{
        SqliteVaultImageArtifactStore, VaultImageArtifactMetadata, VaultImageArtifactPort,
        VaultImageArtifactScope,
    },
    Incarnation, VaultImageIngressFacade,
};
use sha2::{Digest, Sha256};

fn metadata(account: &str, operation: &str, vault: &str) -> VaultImageArtifactMetadata {
    VaultImageArtifactMetadata::new(
        VaultImageArtifactScope::new(account.into(), operation).unwrap(),
        vault,
        11,
        "image/png",
        hex::encode(Sha256::digest(b"image-bytes")),
    )
    .unwrap()
}

async fn begin(
    store: &SqliteVaultImageArtifactStore,
    metadata: &VaultImageArtifactMetadata,
    publish: bool,
) {
    store.begin(metadata.scope()).await.unwrap();
    store
        .write_chunk(metadata.scope(), 0, b"image-bytes")
        .await
        .unwrap();
    if publish {
        store.publish(metadata).await.unwrap();
    }
}

#[tokio::test]
async fn selected_receipt_cleanup_preserves_accepted_and_unrelated_unpublished_images() {
    let (runtime, persistence, _) = super::super::teardown_tests::create_vault_teardown_harness();
    let account = AccountId::from("account-1");
    let mut accepted = super::super::create_vault_tests::seed_rejected_image_cleanup(
        &persistence,
        "retired-image",
    )
    .await;
    accepted.operation_id = "accepted-image".into();
    let create: &mut CreateVaultOperationRecord = accepted.create_vault.as_mut().unwrap();
    let image = create.image.as_mut().unwrap();
    image.object_key = format!(
        "vaults/user-1/vault-cleanup/create/accepted-image-{}",
        image.sha256
    );
    let (request, fingerprint) = super::super::create_vault::create_vault_http_request(
        accepted.vault_id(),
        accepted.create_vault.as_ref().unwrap(),
    )
    .unwrap();
    accepted.request = request;
    accepted.request_fingerprint = fingerprint;
    let before = persistence.snapshot(&account).unwrap();
    assert!(matches!(
        persistence
            .execute(GuardedCommitPlan::new(
                account.clone(),
                Incarnation::from("incarnation-1"),
                before.revision,
                before.lock_epoch,
                vec![PlanMutation::AcceptOperation(accepted)],
            ))
            .unwrap(),
        PlanResult::Applied { .. }
    ));
    runtime.replica.load(&account).await.unwrap().unwrap();
    let path = std::env::temp_dir().join(format!(
        "bittery-scoped-image-cleanup-{}.sqlite",
        bittery_crypto_core::generate_uuid()
    ));
    let artifacts = Arc::new(SqliteVaultImageArtifactStore::open(&path).unwrap());
    let retired = metadata("account-1", "retired-image", "vault-cleanup");
    let accepted = metadata("account-1", "accepted-image", "vault-cleanup");
    let unrelated = metadata("account-1", "still-ingesting", "other-vault");
    let other_account = metadata("account-2", "other-account-image", "vault-cleanup");
    begin(&artifacts, &retired, true).await;
    begin(&artifacts, &accepted, true).await;
    begin(&artifacts, &unrelated, false).await;
    begin(&artifacts, &other_account, true).await;
    runtime.install_vault_image_ingress(
        VaultImageIngressFacade::new(
            "runtime-1",
            Arc::new(super::super::create_vault_tests::ExactImageSourcePort),
            artifacts.clone(),
        )
        .unwrap(),
    );
    let snapshot = runtime.replica.snapshot(&account).unwrap();
    let lock = runtime.account_execution_lock_internal(&account).unwrap();
    let guard = lock.lock().await;
    runtime
        .sweep_retired_vault_images(&snapshot, &["vault-cleanup".into()])
        .await
        .unwrap();
    assert!(artifacts.read_chunk(&retired, 0).await.unwrap().is_none());
    assert_eq!(
        artifacts.read_chunk(&accepted, 0).await.unwrap().unwrap(),
        b"image-bytes"
    );
    artifacts
        .publish(&unrelated)
        .await
        .expect("unrelated in-progress image was preserved");
    assert_eq!(
        artifacts
            .read_chunk(&other_account, 0)
            .await
            .unwrap()
            .unwrap(),
        b"image-bytes"
    );
    let receipt = runtime
        .replica
        .snapshot(&account)
        .unwrap()
        .receipts
        .into_iter()
        .find(|receipt| receipt.operation_id == "retired-image")
        .unwrap();
    let cleanup = receipt.create_vault_cleanup.unwrap();
    assert!(!cleanup.local_artifact_pending);
    assert!(cleanup.remote_staging_pending);
    drop(guard);
    runtime.close().await;
    drop(runtime);
    drop(artifacts);
    std::fs::remove_file(path).unwrap();
}

#[tokio::test]
async fn startup_cleanup_requires_a_facade_only_for_selected_outstanding_local_duties() {
    let (runtime, persistence, _) =
        super::super::teardown_tests::unopened_create_vault_teardown_harness();
    super::super::create_vault_tests::seed_rejected_image_cleanup(&persistence, "pending-image")
        .await;
    let account = AccountId::from("account-1");
    let snapshot = runtime.replica.load(&account).await.unwrap().unwrap();
    assert!(!runtime.ready.load(Ordering::SeqCst));
    let lock = runtime.account_execution_lock_internal(&account).unwrap();
    let _guard = lock.lock().await;
    runtime
        .sweep_retired_vault_images(&snapshot, &["other-vault".into()])
        .await
        .unwrap();
    assert_eq!(
        runtime
            .sweep_retired_vault_images(&snapshot, &["vault-cleanup".into()])
            .await
            .unwrap_err()
            .code,
        RuntimeErrorCode::StorageUnavailable
    );
    assert!(
        runtime.replica.snapshot(&account).unwrap().receipts[0]
            .create_vault_cleanup
            .as_ref()
            .unwrap()
            .local_artifact_pending
    );
}

#[tokio::test]
async fn failed_local_acknowledgement_keeps_the_duty_and_retries_an_already_deleted_image() {
    let (runtime, persistence, replica_port) =
        super::super::teardown_tests::unopened_create_vault_teardown_harness();
    super::super::create_vault_tests::seed_rejected_image_cleanup(&persistence, "pending-image")
        .await;
    let account = AccountId::from("account-1");
    runtime.replica.load(&account).await.unwrap().unwrap();
    let artifacts = Arc::new(crate::vault_image::MemoryVaultImageArtifactStore::default());
    let image = metadata("account-1", "pending-image", "vault-cleanup");
    artifacts.begin(image.scope()).await.unwrap();
    artifacts
        .write_chunk(image.scope(), 0, b"image-bytes")
        .await
        .unwrap();
    artifacts.publish(&image).await.unwrap();
    runtime.install_vault_image_ingress(
        VaultImageIngressFacade::new(
            "runtime-1",
            Arc::new(super::super::create_vault_tests::ExactImageSourcePort),
            artifacts.clone(),
        )
        .unwrap(),
    );
    let snapshot = runtime.replica.snapshot(&account).unwrap();
    let lock = runtime.account_execution_lock_internal(&account).unwrap();
    let _guard = lock.lock().await;
    replica_port.fail_next_guarded_commit();
    assert!(runtime
        .sweep_retired_vault_images(&snapshot, &["vault-cleanup".into()])
        .await
        .is_err());
    assert!(artifacts.read_chunk(&image, 0).await.unwrap().is_none());
    assert!(
        persistence.snapshot(&account).unwrap().receipts[0]
            .create_vault_cleanup
            .as_ref()
            .unwrap()
            .local_artifact_pending
    );
    runtime.replica.remove_cached(&account);
    let reloaded = runtime.replica.load(&account).await.unwrap().unwrap();
    runtime
        .sweep_retired_vault_images(&reloaded, &["vault-cleanup".into()])
        .await
        .unwrap();
    let snapshot = runtime.replica.snapshot(&account).unwrap();
    let cleanup = snapshot.receipts[0].create_vault_cleanup.as_ref().unwrap();
    assert!(!cleanup.local_artifact_pending);
    assert!(cleanup.remote_staging_pending);
}

#[tokio::test]
async fn retired_owner_refuses_cleanup_even_when_no_selected_duty_remains() {
    let (runtime, persistence, _) = super::super::teardown_tests::create_vault_teardown_harness();
    super::super::create_vault_tests::seed_rejected_image_cleanup(&persistence, "pending-image")
        .await;
    let account = AccountId::from("account-1");
    let snapshot = runtime.replica.load(&account).await.unwrap().unwrap();
    runtime.close().await;
    assert_eq!(
        runtime
            .sweep_retired_vault_images(&snapshot, &[])
            .await
            .unwrap_err()
            .code,
        RuntimeErrorCode::Cancelled
    );
}
