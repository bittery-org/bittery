use super::{
    drive::Drive, gather, is_set, look_through, newest_migration, pack,
    protection::verify_with_key, protection::Protection, sync_folder, write_whole, About,
    DataFolder, Failure, Purpose, DATABASE, THIS_RELEASE,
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
    proof: String,
    checked: Option<i64>,
    last: Option<Saved>,
    manual: Option<Saved>,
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

// A stopped container might be invoked with no storage or secret overrides. Only an
// actual start can attest to the coverage of the installation being retired.
pub(crate) fn record_coverage(folder: &DataFolder, own_database: bool) -> Result<(), Failure> {
    let local = own_database && super::has_files(folder) && !external_secrets(folder);
    write_whole(
        &folder.path().join("backup-coverage"),
        &folder.unfinished(),
        if local { b"local" } else { b"external" },
    )?;
    Ok(())
}

pub(super) fn fully_local(folder: &DataFolder) -> io::Result<bool> {
    Ok(fs::read(folder.path().join("backup-coverage"))? == b"local")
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
                    .manual
                    .as_ref()
                    .filter(|saved| plan.regular(&saved.name))
                    .or(plan.last.as_ref())
                    .and_then(|saved| OffsetDateTime::from_unix_timestamp(saved.at).ok())
                    .map(crate::shared::format_timestamp);
                status.failed = folder.path().join(FAILED).exists() || !plan.available();
                status.stale = plan
                    .checked
                    .is_none_or(|at| !(0..2 * DAY).contains(&(now().saturating_sub(at))));
            }
            Err(_) => status.failed = true,
            Ok(None) => {}
        }
    }
    status
}

// Detect even parseable corruption of the public recipient or the producer MAC key.
// Set once when setup has actually opened the first file with the paper key.
fn proof(protection: &Protection) -> Result<String, Failure> {
    Ok(hex::encode(Sha256::digest(serde_json::to_vec(protection)?)))
}

impl Plan {
    fn check_key(&self, key: &str) -> Result<(), Failure> {
        if proof(&Protection::from_key(key)?)? != self.proof {
            return Err("Wrong backup key. The Server was not moved.".into());
        }
        Ok(())
    }

    fn load(folder: &DataFolder) -> Result<Option<Self>, Failure> {
        match fs::read(folder.path().join(SETTINGS)) {
            Ok(bytes) => {
                let plan: Self = serde_json::from_slice(&bytes)?;
                if plan.last.is_none() || plan.proof != proof(&plan.protection)? {
                    return Err("Damaged backup settings. Set up backups again.".into());
                }
                Ok(Some(plan))
            }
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
    fn regular(&self, name: &str) -> bool {
        fs::symlink_metadata(self.destination.join(name)).is_ok_and(|m| m.is_file())
    }

    fn available(&self) -> bool {
        self.regular(&self.marker)
            && self
                .last
                .as_ref()
                .is_some_and(|saved| self.regular(&saved.name))
    }

    fn due(&self, at: i64) -> bool {
        self.checked
            .is_none_or(|checked| !(0..DAY).contains(&at.saturating_sub(checked)))
    }

    fn publish(
        &mut self,
        folder: &DataFolder,
        parts: &Path,
        kind: Kind,
        at: i64,
        drive: &Drive,
        key: Option<&str>,
    ) -> Result<Option<PathBuf>, Failure> {
        drive.check()?;
        let about = look_through(parts)?;
        let fingerprint = fingerprint(parts, &about)?;
        if kind == Kind::Scheduled {
            if let Some(saved) = &self.last {
                if saved.fingerprint == fingerprint
                    && drive.checksum(Path::new(&saved.name)).ok().as_ref() == Some(&saved.checksum)
                {
                    self.checked = Some(at);
                    self.save(folder)?;
                    return Ok(None);
                }
            }
        }

        let tar = parts.join("whole.tar");
        pack(parts, &tar)?;
        let ready = parts.join("encrypted");
        self.protection.encrypt(&tar, &ready)?;
        if let Some(key) = key {
            verify_with_key(&ready, key)?;
        }
        let checksum = checksum(&ready)?;
        if kind == Kind::Move {
            drive.preflight(fs::metadata(&ready)?.len())?;
            write_whole(
                &folder.path().join("move.digest"),
                &folder.unfinished(),
                checksum.as_bytes(),
            )?;
            // No portable copy, even a complete .part, can exist before the source retires.
            fs::rename(&ready, folder.path().join("move.ready"))?;
            sync_folder(folder.path())?;
            return self.deliver_handoff(folder, drive).map(Some);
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
        let target = drive.publish(&ready, Path::new(&name), &checksum)?;
        let saved = Saved {
            at,
            name: name.clone(),
            fingerprint,
            checksum,
        };
        if kind == Kind::Scheduled {
            self.checked = Some(at);
            self.last = Some(saved);
            self.manual = None;
            self.scheduled.push(name);
        } else {
            // Extra files can be removed at will. They never replace a scheduled copy.
            self.manual = Some(saved);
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
                drive.check()?;
                match drive.remove(old) {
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
    fn deliver_handoff(&self, folder: &DataFolder, drive: &Drive) -> Result<PathBuf, Failure> {
        let ready = folder.path().join("move.ready");
        let expected = fs::read_to_string(folder.path().join("move.digest"))?;
        if checksum(&ready)? != expected {
            return Err(
                "Damaged final backup. Keep the Server stopped and recover from a verified copy."
                    .into(),
            );
        }
        let target = PathBuf::from(format!("bittery-move-{expected}.bittery"));
        if let Some(previous) = drive.previous_handoff(&target)? {
            if drive.checksum(&previous)? != expected {
                return Err("The move file has changed.".into());
            }
            return Ok(self.destination.join(previous));
        }
        drive.publish(&ready, &target, &expected)
    }
}

pub(super) fn checksum(path: &Path) -> io::Result<String> {
    checksum_reader(File::open(path)?)
}

pub(super) fn checksum_reader(mut input: impl io::Read) -> io::Result<String> {
    let mut hash = Sha256::new();
    io::copy(&mut input, &mut super::HashWriter(&mut hash))?;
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
    // The full dump is archived. Ignore only the rows of transient authentication
    // tables when deciding whether to spend a daily retention slot.
    let mut volatile = false;
    while sql.read_until(b'\n', &mut line)? != 0 {
        if volatile {
            volatile = !line.starts_with(b"\\.");
        } else if let Some(copy) = line.strip_prefix(b"COPY public.") {
            let name = copy.split(|byte| *byte == b' ').next().unwrap_or_default();
            volatile = matches!(
                name,
                b"session"
                    | b"ended_session"
                    | b"login_attempt"
                    | b"rate_limit_state"
                    | b"verification_code"
            );
            hash.update(&line);
        } else if !line.starts_with(b"\\restrict ") && !line.starts_with(b"\\unrestrict ") {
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
    let protection = Protection::from_key(key)?;
    let plan = Plan {
        destination,
        marker,
        proof: proof(&protection)?,
        protection,
        last: None,
        manual: None,
        checked: None,
        scheduled: Vec::new(),
    };
    // The existing plan remains in force until the first new file has proved itself.
    let result = run(folder, plan, Kind::Scheduled, &alone, Some(key)).await;
    if result.is_ok() {
        note_result(folder, &result);
    }
    result?.ok_or_else(|| "No backup made.".into())
}

/// Only an explicitly confirmed retry may redirect the same retired snapshot. Keep
/// the new destination across another interruption. Never regenerate the archive.
pub(super) fn redirect(folder: &DataFolder, directory: &Path, key: &str) -> Result<(), Failure> {
    let ready = folder.path().join("move.ready");
    let mut plan = Plan::load(folder)?.ok_or("Missing backup settings.")?;
    plan.check_key(key)?;
    let expected = fs::read_to_string(folder.path().join("move.digest"))?;
    if checksum(&ready)? != expected {
        return Err("Missing or damaged pending move.".into());
    }
    verify_with_key(&ready, key)?;
    let name = PathBuf::from(format!("bittery-move-{expected}.bittery"));
    if let Ok(previous) = Drive::open(&plan.destination, &plan.marker, false) {
        if previous.previous_handoff(&name)?.is_some() {
            return Err("The original drive has the move already. Use that drive.".into());
        }
    }
    let destination = directory.canonicalize()?;
    if !destination.is_dir() || destination.starts_with(folder.path().canonicalize()?) {
        return Err("Choose an existing folder outside the Server data folder.".into());
    }
    plan.destination = destination;
    plan.marker = format!(".bittery-{:032x}", rand::random::<u128>());
    let drive = Drive::open(&plan.destination, &plan.marker, true)?;
    drive.preflight(fs::metadata(ready)?.len())?;
    plan.save(folder)
}

pub(super) fn check_move_key(folder: &DataFolder, key: &str) -> Result<(), Failure> {
    let plan = Plan::load(folder)?.ok_or("Set up backups first.")?;
    plan.check_key(key)
}

pub(super) async fn make(
    folder: &DataFolder,
    kind: Kind,
    alone: &File,
    key: Option<&str>,
) -> Result<Option<PathBuf>, Failure> {
    let plan = Plan::load(folder)?.ok_or("Choose a folder first with bittery backup setup DIR.")?;
    run(folder, plan, kind, alone, key).await
}

async fn run(
    folder: &DataFolder,
    mut plan: Plan,
    kind: Kind,
    alone: &File,
    key: Option<&str>,
) -> Result<Option<PathBuf>, Failure> {
    if folder.restore().try_exists()? || folder.update().try_exists()? {
        return Err("Finish the restore or update first.".into());
    }
    let drive = Drive::open(&plan.destination, &plan.marker, plan.last.is_none())?;
    if kind == Kind::Move {
        let key = key.ok_or("A move needs the backup key.")?;
        plan.check_key(key)?;
        if folder.path().join("move.ready").try_exists()? {
            verify_with_key(&folder.path().join("move.ready"), key)?;
            return plan.deliver_handoff(folder, &drive).map(Some);
        }
    }
    let key = key.map(|value| zeroize::Zeroizing::new(value.to_owned()));
    let parts = gather(
        folder,
        THIS_RELEASE,
        newest_migration(),
        if kind == Kind::Move {
            Purpose::Move
        } else {
            Purpose::Recovery
        },
        alone,
    )
    .await?;
    let folder = folder.clone();
    // A shutdown may cancel the waiting task while the filesystem still has the last write.
    // Keep restore, update and the next start out until the blocking work is really done.
    let writing = alone.try_clone()?;
    tokio::task::spawn_blocking(move || {
        let _writing = writing;
        let result = plan.publish(
            &folder,
            &parts,
            kind,
            now(),
            &drive,
            key.as_ref().map(|value| value.as_str()),
        );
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
        Ok(Some(plan)) if plan.due(now()) => run(&folder, plan, Kind::Scheduled, &lock, None).await,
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
            proof: proof(&Protection::from_key(&key).unwrap()).unwrap(),
            last: None,
            manual: None,
            checked: None,
            scheduled: vec![],
        };
        fs::write(drive.path().join("present"), "").unwrap();
        let unrelated = drive.path().join("bittery-daily-other.bittery");
        fs::write(&unrelated, "unrelated").unwrap();
        let mounted = Drive::open(drive.path(), &plan.marker, false).unwrap();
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
            plan.publish(
                &root,
                &parts(n, guard),
                Kind::Scheduled,
                day * DAY,
                &mounted,
                None,
            )
        };
        let first = save(&mut plan, 1, 1, "one").unwrap().unwrap();
        let mut plan = Plan::load(&root).unwrap().unwrap();
        assert!(!plan.due(2 * DAY - 1));
        assert!(plan.due(2 * DAY));
        assert!(
            plan.due(-DAY),
            "the clock was corrected after a future backup"
        );
        assert!(save(&mut plan, 1, 2, "unchanged").unwrap().is_none());
        assert_eq!(plan.last.as_ref().unwrap().at, DAY);
        assert!(status(Some(&root), false).stale);
        let second = save(&mut plan, 2, 3, "two").unwrap().unwrap();
        let third = save(&mut plan, 3, 4, "three").unwrap().unwrap();
        let bad = parts(4, "bad");
        fs::write(bad.join(DATABASE), "truncated").unwrap();
        assert!(plan
            .publish(&root, &bad, Kind::Scheduled, 5 * DAY, &mounted, None)
            .is_err());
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
