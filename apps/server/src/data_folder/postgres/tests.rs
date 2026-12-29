use super::*;
use crate::data_folder::tests::TestFolder;
use sqlx::{query, query_scalar};

fn desktop(root: &Path, bin: PathBuf) -> DataFolder {
    DataFolder::desktop(root.join("Desktop data"), bin)
}

#[cfg(unix)]
#[tokio::test]
async fn a_socket_directory_that_is_shared_or_a_link_is_refused_before_any_start() {
    use std::os::unix::fs::{symlink, PermissionsExt};

    let root = TestFolder::ready();
    let folder = desktop(root.path(), root.path().join("bin"));
    let _taken = folder.take().unwrap();
    let sockets = socket_folder(&folder);
    fs::create_dir(&sockets).unwrap();
    fs::set_permissions(&sockets, fs::Permissions::from_mode(0o755)).unwrap();
    let refused = || async {
        let why = OwnPostgres::start(&folder).await.err().unwrap();
        assert!(why.to_string().contains("not a private folder"), "{why}");
        assert!(!folder.postgres().exists());
    };
    refused().await;
    fs::remove_dir(&sockets).unwrap();
    symlink(root.path(), &sockets).unwrap();
    refused().await;
    fs::remove_file(sockets).unwrap();
}

#[tokio::test]
async fn an_unrelated_process_with_a_reused_number_is_never_signalled() {
    let root = TestFolder::ready();
    let folder = desktop(root.path(), root.path().join("no-programs"));
    let _taken = folder.take().unwrap();
    private_folder(&folder.postgres()).unwrap();
    fs::write(folder.postgres().join("PG_VERSION"), "18").unwrap();
    let id = process::id();
    fs::write(folder.postgres().join("postmaster.pid"), format!("{id}\n")).unwrap();
    assert!(desktop::prepare(&folder, folder.bin.as_deref().unwrap())
        .await
        .is_err());
    assert_eq!(pid(&folder.postgres()), Some(id));
}

fn bin() -> PathBuf {
    std::env::var_os("BITTERY_POSTGRES_BIN")
        .expect("absolute path to the postgresql/bin to test")
        .into()
}

async fn write_one(folder: &DataFolder) {
    #[cfg(windows)]
    {
        let mut wrong = url::Url::parse(&url(folder)).unwrap();
        wrong.set_password(Some("wrong")).unwrap();
        assert!(PgConnection::connect(wrong.as_str()).await.is_err());
    }
    let mut db = PgConnection::connect(&url(folder)).await.unwrap();
    let listen: String = query_scalar("SHOW listen_addresses")
        .fetch_one(&mut db)
        .await
        .unwrap();
    assert_eq!(listen, if cfg!(windows) { "127.0.0.1" } else { "" });
    query("CREATE TABLE confirmed AS SELECT 42 AS value")
        .execute(&mut db)
        .await
        .unwrap();
    db.close().await.unwrap();
}

async fn check_one(folder: &DataFolder) {
    let mut db = PgConnection::connect(&url(folder)).await.unwrap();
    let value: i32 = query_scalar("SELECT value FROM confirmed")
        .fetch_one(&mut db)
        .await
        .unwrap();
    assert_eq!(value, 42);
    db.close().await.unwrap();
}

#[tokio::test]
#[ignore = "needs BITTERY_POSTGRES_BIN from the Desktop bundle"]
async fn desktop_restarts_after_an_orphan_and_a_database_crash() {
    let root = TestFolder::ready();
    let folder = desktop(root.path(), bin());
    let _taken = folder.take().unwrap();
    folder.make_ready().unwrap();
    let mut orphan = OwnPostgres::start(&folder).await.unwrap();
    write_one(&folder).await;
    // The Server went away and left PostgreSQL in this folder.
    let folder = desktop(root.path(), bin());
    let mut next = OwnPostgres::start(&folder).await.unwrap();
    assert!(orphan.ended().await.unwrap().success());
    check_one(&folder).await;
    // One new write has been confirmed and another is in progress when PostgreSQL itself dies.
    let mut db = PgConnection::connect(&url(&folder)).await.unwrap();
    query("UPDATE confirmed SET value = 61")
        .execute(&mut db)
        .await
        .unwrap();
    let mut pending = db.begin().await.unwrap();
    query("UPDATE confirmed SET value = 99")
        .execute(&mut *pending)
        .await
        .unwrap();
    next.process.kill().await.unwrap();
    drop(pending);
    drop(db);
    let folder = desktop(root.path(), bin());
    let last = OwnPostgres::start(&folder).await.unwrap();
    let mut db = PgConnection::connect(&url(&folder)).await.unwrap();
    let saved: i32 = query_scalar("SELECT value FROM confirmed")
        .fetch_one(&mut db)
        .await
        .unwrap();
    assert_eq!(saved, 61);
    db.close().await.unwrap();
    let dump = tool("pg_dump", &folder)
        .arg("--data-only")
        .output()
        .await
        .unwrap();
    assert!(dump.status.success());
    assert!(String::from_utf8_lossy(&dump.stdout).contains("61"));
    last.stop().await;
    assert!(!folder.postgres().join("postmaster.pid").exists());
    #[cfg(unix)]
    fs::remove_dir(socket_folder(&folder)).unwrap();
}

/// As if the orphan had come to its folder only after `prepare` had looked there.
#[cfg(windows)]
#[tokio::test]
#[ignore = "needs BITTERY_POSTGRES_BIN from the Desktop bundle"]
async fn a_late_orphan_is_ended_before_its_file_goes() {
    let root = TestFolder::ready();
    let folder = desktop(root.path(), bin());
    let _taken = folder.take().unwrap();
    folder.make_ready().unwrap();
    let mut orphan = OwnPostgres::start(&folder).await.unwrap();
    write_one(&folder).await;
    let folder = desktop(root.path(), bin());
    WindowsDatabase::prepare(&folder).unwrap();
    let process = windows::Child::start(&folder).await.unwrap();
    let next = OwnPostgres {
        process,
        folder: folder.clone(),
    };
    assert!(orphan.ended().await.unwrap().success());
    check_one(&folder).await;
    next.stop().await;
}

#[tokio::test]
#[ignore = "needs BITTERY_POSTGRES_BIN and the preceding major in ../previous/bin"]
async fn desktop_upgrades_an_older_database_and_keeps_the_original() {
    let root = TestFolder::ready();
    let old = desktop(root.path(), bin().parent().unwrap().join("previous/bin"));
    let _taken = old.take().unwrap();
    old.make_ready().unwrap();
    let first = OwnPostgres::start(&old).await.unwrap();
    write_one(&old).await;
    first.stop().await;
    // Simulate an interrupted switch. The next try must not create an empty database.
    let saved = old.path().join("postgres-before-upgrade");
    fs::rename(old.postgres(), &saved).unwrap();
    let previous = fs::read_to_string(saved.join("PG_VERSION")).unwrap();
    let folder = desktop(root.path(), bin());
    let next = OwnPostgres::start(&folder).await.unwrap();
    check_one(&folder).await;
    next.stop().await;
    assert_eq!(
        fs::read_to_string(saved.join("PG_VERSION")).unwrap(),
        previous
    );
    assert_ne!(
        fs::read_to_string(folder.postgres().join("PG_VERSION")).unwrap(),
        previous
    );
    #[cfg(unix)]
    fs::remove_dir(socket_folder(&folder)).unwrap();
}
