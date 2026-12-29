//! A Desktop process can die alone. Its PostgreSQL may still be starting or repairing itself.
use super::{
    check_private, create, pid, private_folder, program, stop, sync_folder, DataFolder, Failure,
};
use std::{fs, path::Path};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use tokio::process::Command;

pub(super) async fn prepare(folder: &DataFolder, bin: &Path) -> Result<(), Failure> {
    if !bin.is_absolute() || !folder.path().is_absolute() {
        return Err("Desktop needs absolute paths for its database and PostgreSQL".into());
    }
    let data = folder.postgres();
    let previous = folder.path().join("postgres-before-upgrade");
    // A crash between the two renames leaves no 'postgres'. Roll back to the untouched original.
    if !data.try_exists()? && previous.try_exists()? {
        fs::rename(&previous, &data)?;
        sync_folder(folder.path())?;
    }
    if !data.try_exists()? {
        return Ok(());
    }

    let work = folder.path().join("postgres-upgrade");
    let new = work.join("new");
    if work.try_exists()? {
        check_private(&work)?;
        if !processes(&work, UPGRADE_TOOLS)?.is_empty() {
            return Err("A PostgreSQL upgrade is still in progress.".into());
        }
        if new.try_exists()? {
            end_previous(folder, &new).await?;
        }
        fs::remove_dir_all(&work)?;
    }

    end_previous(folder, &data).await?;
    let installed = major(&data)?;
    let bundled = version(bin).await?;
    if bundled == installed {
        return Ok(());
    }
    if bundled < installed {
        return Err(format!("This database needs PostgreSQL {installed} or newer.").into());
    }

    // Only a release that changes the major version ships the previous one too.
    let old_bin = bin
        .parent()
        .ok_or("Missing PostgreSQL folder")?
        .join("previous/bin");
    if version(&old_bin).await? != installed {
        return Err(format!("PostgreSQL {installed} is needed to upgrade this database.").into());
    }
    private_folder(&work)?;
    create(folder, &new).await?;
    let mut upgrade = Command::from(program(folder, "pg_upgrade"));
    #[cfg(unix)]
    upgrade.arg("--socketdir").arg(super::socket_folder(folder));
    #[cfg(windows)]
    folder.database().upgrade(&mut upgrade);
    // Never use --link. The old cluster must still work after an interruption at any point.
    let result = upgrade
        .current_dir(&work)
        .arg("--copy")
        .arg("--username")
        .arg(super::USER)
        .arg("--old-bindir")
        .arg(&old_bin)
        .arg("--new-bindir")
        .arg(bin)
        .arg("--old-datadir")
        .arg(&data)
        .arg("--new-datadir")
        .arg(&new)
        .kill_on_drop(true)
        .output()
        .await?;
    if !result.status.success() || major(&new)? != bundled {
        return Err(format!(
            "PostgreSQL could not upgrade the database. The old one is still there. {}",
            String::from_utf8_lossy(&result.stderr)
        )
        .into());
    }
    if previous.try_exists()? {
        fs::rename(
            &previous,
            folder
                .path()
                .join(format!("postgres-{}", major(&previous)?)),
        )?;
    }
    fs::rename(&data, previous)?;
    sync_folder(folder.path())?;
    fs::rename(&new, &data)?;
    sync_folder(folder.path())?;
    fs::remove_dir_all(&work)?;
    Ok(())
}

async fn version(bin: &Path) -> Result<u16, Failure> {
    let output = Command::from(super::program_at(Some(bin), "postgres"))
        .arg("--version")
        .output()
        .await?;
    let text = std::str::from_utf8(&output.stdout)?;
    let number = text
        .split_whitespace()
        .nth(2)
        .and_then(|v| v.split('.').next());
    Ok(number
        .ok_or("PostgreSQL did not say its version")?
        .parse()?)
}

fn major(data: &Path) -> Result<u16, Failure> {
    Ok(fs::read_to_string(data.join("PG_VERSION"))?
        .trim()
        .parse()?)
}

/// `pg_ctl stop` trusts the number in postmaster.pid. It may now name another process.
/// PostgreSQL changes to its data directory before making that file, as do its workers.
pub(super) async fn end_previous(folder: &DataFolder, data: &Path) -> Result<(), Failure> {
    check_private(data)?;
    for _ in 0..20 {
        let running = processes(data, &["postgres"])?;
        if running.is_empty() {
            // PostgreSQL itself checks the PID and shared memory before removing a stale file.
            return Ok(());
        }
        if pid(data).is_some_and(|id| running.contains(&id)) && !stop(folder, data).await {
            break;
        }
        // The postmaster may already have died while its children are still ending.
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    Err("PostgreSQL still has processes in this folder.".into())
}

/// A number from an old file may belong to any program by now.
#[cfg(windows)]
pub(super) fn is_postgres(id: u32) -> bool {
    let id = sysinfo::Pid::from_u32(id);
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[id]),
        true,
        ProcessRefreshKind::nothing()
            .without_tasks()
            .with_exe(UpdateKind::Always),
    );
    system
        .process(id)
        .and_then(|process| process.exe())
        .and_then(Path::file_stem)
        .is_some_and(|name| name == "postgres")
}

/// An interrupted upgrade can leave one of these in its working directory.
const UPGRADE_TOOLS: &[&str] = &[
    "pg_upgrade",
    "initdb",
    "pg_ctl",
    "pg_dump",
    "pg_dumpall",
    "pg_restore",
    "psql",
    "vacuumdb",
];

fn processes(data: &Path, programs: &[&str]) -> std::io::Result<Vec<u32>> {
    let path = fs::canonicalize(data)?;
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .without_tasks()
            .with_exe(UpdateKind::Always)
            .with_cwd(UpdateKind::Always),
    );
    let mut found = Vec::new();
    for process in system.processes().values() {
        let name = process
            .exe()
            .and_then(Path::file_stem)
            .and_then(|name| name.to_str());
        if !name.is_some_and(|name| programs.contains(&name)) {
            continue;
        }
        if process
            .cwd()
            .and_then(|cwd| fs::canonicalize(cwd).ok())
            .as_ref()
            == Some(&path)
        {
            found.push(process.pid().as_u32());
        }
    }
    Ok(found)
}
