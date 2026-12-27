use super::{
    gather, is_set, look_through, newest_migration, pack, protection::Protection, sync_folder,
    write_whole, About, DataFolder, Failure, Purpose, DATABASE, THIS_RELEASE,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader},
    path::{Path, PathBuf},
};
use time::OffsetDateTime;
use utoipa::ToSchema;

const DAY: i64 = 86_400;
const KEEP: usize = 3;
const SETTINGS: &str = "backup.json";
const FAILED: &str = "backup-failed";

/// No file paths, keys or underlying I/O errors leave the Server.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BackupStatus {
    pub enabled: bool,
    pub last_backup: Option<String>,
    pub failed: bool,
    pub stale: bool,
    pub external_database: bool,
    pub external_storage: bool,
    pub external_secrets: bool,
}

#[derive(Serialize, Deserialize)]
struct Plan {
    destination: PathBuf,
    marker: String,
    protection: Protection,
    checked: Option<i64>,
    last: Option<Saved>,
    scheduled: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct Saved {
    at: i64,
    name: String,
    fingerprint: String,
    checksum: String,
}

fn now() -> i64 {
    OffsetDateTime::now_utc().unix_timestamp()
}

pub(super) fn external_secrets(folder: &DataFolder) -> bool {
    !folder.is_desktop() && (is_set("JWT_SECRET") || is_set("BITTERY_DOOR_KEY"))
}

pub(crate) fn status(folder: Option<&DataFolder>, external_storage: bool) -> BackupStatus {
    let mut status = BackupStatus {
        enabled: false,
        last_backup: None,
        failed: false,
        stale: false,
        external_database: folder.is_none(),
        external_storage,
        external_secrets: folder.is_none_or(external_secrets),
    };
    if let Some(folder) = folder {
        match Plan::load(folder) {
            Ok(Some(plan)) => {
                status.enabled = true;
                status.last_backup = plan
                    .last
                    .as_ref()
                    .and_then(|saved| OffsetDateTime::from_unix_timestamp(saved.at).ok())
                    .map(crate::shared::format_timestamp);
                status.failed = folder.path().join(FAILED).exists() || !plan.available();
                status.stale = plan
                    .checked
                    .is_none_or(|at| !(0..2 * DAY).contains(&(now() - at)));
            }
            Err(_) => status.failed = true,
            Ok(None) => {}
        }
    }
    status
}

impl Plan {
    fn load(folder: &DataFolder) -> Result<Option<Self>, Failure> {
        match fs::read(folder.path().join(SETTINGS)) {
            Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    fn save(&self, folder: &DataFolder) -> Result<(), Failure> {
        write_whole(
            &folder.path().join(SETTINGS),
            &folder.unfinished(),
            &serde_json::to_vec(self)?,
        )?;
        Ok(())
    }

    /// An absent USB drive must not silently turn into a directory on the system disk.
    fn available(&self) -> bool {
        let regular = |name: &str| {
            fs::symlink_metadata(self.destination.join(name)).is_ok_and(|m| m.is_file())
        };
        regular(&self.marker) && self.last.as_ref().is_none_or(|saved| regular(&saved.name))
    }

    fn due(&self, at: i64) -> bool {
        self.last.as_ref().is_none_or(|last| at - last.at >= DAY)
            && self.checked.is_none_or(|checked| at - checked >= DAY)
    }

    fn publish(
        &mut self,
        folder: &DataFolder,
        parts: &Path,
        kind: Kind,
        at: i64,
    ) -> Result<Option<PathBuf>, Failure> {
        let about = look_through(parts)?;
        let fingerprint = fingerprint(parts, &about)?;
        if kind == Kind::Scheduled {
            if let Some(saved) = &self.last {
                if saved.fingerprint == fingerprint
                    && checksum(&self.destination.join(&saved.name)).ok().as_ref()
                        == Some(&saved.checksum)
                {
                    self.checked = Some(at);
                    self.save(folder)?;
                    return Ok(None);
                }
            }
        }

        let tar = parts.join("whole.tar");
        pack(parts, &tar)?;
        if kind == Kind::Move {
            let ready = parts.join("handoff");
            self.protection.encrypt(&tar, &ready)?;
            // No portable copy, even a complete .part, can exist before the source retires.
            fs::rename(&ready, folder.path().join("move.ready"))?;
            sync_folder(folder.path())?;
            return deliver_handoff(folder, &self.destination).map(Some);
        }
        let prefix = if kind == Kind::Manual {
            "backup"
        } else {
            "daily"
        };
        let name = format!(
            "bittery-{prefix}-{at}-{:032x}.bittery",
            rand::random::<u128>()
        );
        let target = self.destination.join(&name);
        let partial = target.with_extension("part");
        let publish = || -> Result<String, Failure> {
            self.protection.encrypt(&tar, &partial)?;
            let verified = checksum(&partial)?;
            fs::rename(&partial, &target)?;
            sync_folder(&self.destination)?;
            if checksum(&target)? != verified {
                return Err("The backup changed during publication.".into());
            }
            Ok(verified)
        };
        let checksum = publish().inspect_err(|_| {
            let _ = fs::remove_file(&partial);
        })?;
        self.checked = Some(at);
        self.last = Some(Saved {
            at,
            name: name.clone(),
            fingerprint,
            checksum,
        });
        if kind == Kind::Scheduled {
            self.scheduled.push(name);
        }
        self.save(folder)?;
        // Only our recorded daily files. Manual files, moves and other installations are untouched.
        if self.scheduled.len() > KEEP {
            while self.scheduled.len() > KEEP {
                let old = &self.scheduled[0];
                if Path::new(old).file_name() != Some(old.as_ref())
                    || !old.starts_with("bittery-daily-")
                {
                    return Err("Invalid backup record.".into());
                }
                match fs::remove_file(self.destination.join(old)) {
                    Ok(()) => {}
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                    Err(error) => return Err(error.into()),
                }
                self.scheduled.remove(0);
            }
            self.save(folder)?;
        }
        Ok(Some(target))
    }
}

// The destination may have consumed the drive copy before the source recorded completion.
// Look for that installation's receipt even when the original name has disappeared.
fn previous_handoff(directory: &Path, target: &Path) -> io::Result<Option<PathBuf>> {
    if target.try_exists()? {
        return Ok(Some(target.to_owned()));
    }
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "used")
            && path.with_extension("").file_stem() == target.file_stem()
        {
            return Ok(Some(path));
        }
    }
    Ok(None)
}

/// A retry after a crash uses one name, even if the previous copy already reached the drive.
fn deliver_handoff(folder: &DataFolder, directory: &Path) -> Result<PathBuf, Failure> {
    let ready = folder.path().join("move.ready");
    let expected = checksum(&ready)?;
    let target = directory.join(format!("bittery-move-{expected}.bittery"));
    if let Some(previous) = previous_handoff(directory, &target)? {
        if !fs::symlink_metadata(&previous)?.is_file() || checksum(&previous)? != expected {
            return Err("The move file has changed.".into());
        }
        return Ok(previous);
    }
    let partial = target.with_extension(format!("{:032x}.part", rand::random::<u128>()));
    let copy = || -> Result<(), Failure> {
        let mut file = crate::data_folder::private_file(&partial)?;
        io::copy(&mut File::open(&ready)?, &mut file)?;
        file.sync_all()?;
        drop(file);
        if checksum(&partial)? != expected {
            return Err("Incomplete transfer.".into());
        }
        fs::rename(&partial, &target)?;
        sync_folder(directory)?;
        Ok(())
    };
    copy().inspect_err(|_| {
        let _ = fs::remove_file(&partial);
    })?;
    Ok(target)
}

pub(super) fn checksum(path: &Path) -> io::Result<String> {
    let mut hash = Sha256::new();
    io::copy(&mut File::open(path)?, &mut super::HashWriter(&mut hash))?;
    Ok(hex::encode(hash.finalize()))
}

/// pg_dump chooses a random psql guard on each run. Ignore only the two guard lines, never
/// reuse a predictable guard. Include settings, secrets, file paths and their content hashes.
fn fingerprint(parts: &Path, about: &About) -> Result<String, Failure> {
    let mut hash = Sha256::new();
    for (name, value) in &about.contents {
        if name != DATABASE {
            hash.update(name);
            hash.update([0]);
            hash.update(value);
        }
    }
    let mut sql = BufReader::new(File::open(parts.join(DATABASE))?);
    let mut line = Vec::new();
    while sql.read_until(b'\n', &mut line)? != 0 {
        if !line.starts_with(b"\\restrict ") && !line.starts_with(b"\\unrestrict ") {
            hash.update(&line);
        }
        line.clear();
    }
    Ok(hex::encode(hash.finalize()))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Scheduled,
    Manual,
    Move,
}

pub(super) async fn configure(
    folder: &DataFolder,
    directory: &Path,
    key: &str,
) -> Result<PathBuf, Failure> {
    let alone = folder.work_alone()?;
    let destination = directory.canonicalize()?;
    if !destination.is_dir() || destination.starts_with(folder.path().canonicalize()?) {
        return Err("Choose an existing folder outside the Server data folder.".into());
    }
    let marker = format!(".bittery-{:032x}", rand::random::<u128>());
    let plan = Plan {
        destination,
        marker,
        protection: Protection::from_key(key)?,
        last: None,
        checked: None,
        scheduled: Vec::new(),
    };
    crate::data_folder::private_file(&plan.destination.join(&plan.marker))?.sync_all()?;
    // The existing plan remains in force until the first new file has proved itself.
    let marker = plan.destination.join(&plan.marker);
    let result = run(folder, plan, Kind::Scheduled, &alone).await;
    if result.is_err() {
        let _ = fs::remove_file(marker);
    } else {
        note_result(folder, &result);
    }
    result?.ok_or_else(|| "No backup made.".into())
}

pub(super) async fn make(
    folder: &DataFolder,
    kind: Kind,
    alone: &File,
) -> Result<Option<PathBuf>, Failure> {
    let plan = Plan::load(folder)?.ok_or("Choose a folder first with bittery backup setup DIR.")?;
    run(folder, plan, kind, alone).await
}

async fn run(
    folder: &DataFolder,
    mut plan: Plan,
    kind: Kind,
    alone: &File,
) -> Result<Option<PathBuf>, Failure> {
    if folder.restore().try_exists()? || folder.update().try_exists()? {
        return Err("Finish the restore or update first.".into());
    }
    if !fs::symlink_metadata(plan.destination.join(&plan.marker)).is_ok_and(|m| m.is_file()) {
        return Err("The backup folder is unavailable. Reconnect the drive.".into());
    }
    if kind == Kind::Move && folder.path().join("move.ready").try_exists()? {
        return deliver_handoff(folder, &plan.destination).map(Some);
    }
    let parts = gather(
        folder,
        THIS_RELEASE,
        newest_migration(),
        if kind == Kind::Move {
            Purpose::Move
        } else {
            Purpose::Recovery
        },
    )
    .await?;
    let folder = folder.clone();
    // A shutdown may cancel the waiting task while the filesystem still has the last write.
    // Keep restore, update and the next start out until the blocking work is really done.
    let writing = alone.try_clone()?;
    tokio::task::spawn_blocking(move || {
        let _writing = writing;
        let result = plan.publish(&folder, &parts, kind, now());
        let _ = fs::remove_dir_all(&parts);
        result
    })
    .await?
}

pub(crate) async fn scheduled(folder: DataFolder) -> Result<(), Failure> {
    let lock = File::create(folder.work_lock())?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(fs::TryLockError::WouldBlock) => return Ok(()),
        Err(fs::TryLockError::Error(error)) => return Err(error.into()),
    }
    let result = match Plan::load(&folder) {
        Ok(Some(plan)) if plan.due(now()) => run(&folder, plan, Kind::Scheduled, &lock).await,
        Ok(_) => return Ok(()),
        Err(error) => Err(error),
    };
    note_result(&folder, &result);
    result.map(|_| ()).map_err(|_| {
        "Cannot verify a scheduled backup. Check the drive, free space and permissions.".into()
    })
}

pub(super) fn note_result(folder: &DataFolder, result: &Result<Option<PathBuf>, Failure>) {
    let failed = folder.path().join(FAILED);
    match result {
        Err(_) => {
            let _ = write_whole(&failed, &folder.unfinished(), b"failed");
        }
        Ok(_) => {
            let _ = fs::remove_file(failed);
        }
    }
}

pub(super) fn reset(folder: &DataFolder) -> io::Result<()> {
    for name in [SETTINGS, FAILED] {
        let path = folder.path().join(name);
        if path.try_exists()? {
            fs::remove_file(path)?;
        }
    }
    sync_folder(folder.path())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data_folder::{backup, tests::TestFolder};

    #[test]
    fn only_a_verified_change_gets_a_day_and_replaces_the_oldest_daily_file() {
        let root = TestFolder::ready();
        let drive = TestFolder::ready();
        let key = backup::new_backup_key();
        let mut plan = Plan {
            destination: drive.path().to_owned(),
            marker: "present".into(),
            protection: Protection::from_key(&key).unwrap(),
            last: None,
            checked: None,
            scheduled: vec![],
        };
        fs::write(drive.path().join("present"), "").unwrap();
        let unrelated = drive.path().join("bittery-daily-other.bittery");
        fs::write(&unrelated, "unrelated").unwrap();
        let parts = |number: usize, guard: &str| {
            let path = root.unfinished().join(guard);
            fs::create_dir(&path).unwrap();
            fs::write(
                path.join(DATABASE),
                format!("\\restrict {guard}\nSELECT {number};\n\\unrestrict {guard}\n"),
            )
            .unwrap();
            backup::seal_for(
                &path,
                "0.6.0".into(),
                newest_migration(),
                true,
                Purpose::Recovery,
            )
            .unwrap();
            path
        };
        let save = |plan: &mut Plan, n, day, guard: &str| {
            plan.publish(&root, &parts(n, guard), Kind::Scheduled, day * DAY)
        };
        let first = save(&mut plan, 1, 1, "one").unwrap().unwrap();
        let mut plan = Plan::load(&root).unwrap().unwrap();
        assert!(!plan.due(2 * DAY - 1));
        assert!(plan.due(2 * DAY));
        assert!(save(&mut plan, 1, 2, "unchanged").unwrap().is_none());
        assert_eq!(plan.last.as_ref().unwrap().at, DAY);
        assert!(status(Some(&root), false).stale);
        let second = save(&mut plan, 2, 3, "two").unwrap().unwrap();
        let third = save(&mut plan, 3, 4, "three").unwrap().unwrap();
        let bad = parts(4, "bad");
        fs::write(bad.join(DATABASE), "truncated").unwrap();
        assert!(plan.publish(&root, &bad, Kind::Scheduled, 5 * DAY).is_err());
        assert!(first.exists() && second.exists() && third.exists());
        let fourth = save(&mut plan, 4, 5, "four").unwrap().unwrap();
        assert!(!first.exists());
        assert!(second.exists() && third.exists() && fourth.exists() && unrelated.exists());
        assert_eq!(plan.scheduled.len(), KEEP);
        let good = fs::read(&fourth).unwrap();
        let bytes = fs::read(root.path().join(SETTINGS)).unwrap();
        assert!(!bytes.windows(key.len()).any(|part| part == key.as_bytes()));
        // At the next check a corrupted copy never counts as a successful unchanged backup.
        fs::write(&fourth, &good[..good.len() - 1]).unwrap();
        assert!(save(&mut plan, 4, 6, "repair").unwrap().is_some());
    }
}
