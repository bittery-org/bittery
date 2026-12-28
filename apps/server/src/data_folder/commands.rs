//! What somebody types beside a running Bittery: `docker exec bittery bittery backup`.
use std::{
    io::{IsTerminal, Write},
    path::Path,
    time::Duration,
};

use super::{backup, https, is_set, DataFolder, Failure};
use crate::{config::Config, domains::door};
use zeroize::Zeroizing;

const USAGE: &str = "Usage: bittery [COMMAND]

Without a command it starts the Server.

  address               Show the private address and pairing QR code when pinned
  backup setup DIR      Choose an existing folder and save the first encrypted backup
  backup                Save another encrypted backup now
  move                  With the Server stopped, retire it and export its final snapshot
  move --to DIR         Redirect an unfinished export to a replacement drive
  restore FILE          Recover with new secrets and HTTPS identity
  restore FILE --move   Import a move file under its original name on a new computer
  restore DIR           Roll back to a private pre-update folder

After a successful export the move file cannot be issued again. If lost before
import, keep the old Server off and restore an ordinary backup without --move.
Changes since that backup may be lost.

For automation, --yes confirms replacement or retirement. Supply the backup key
on standard input with --key-stdin, never on the command line.";

pub async fn run(arguments: &[String]) -> Result<(), Failure> {
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match arguments.as_slice() {
        ["address"] => address().await,
        // `deploy/container/start.sh` asks this, so that the answer is the one of the Server.
        ["keeps-nothing"] => match DataFolder::from_env() {
            Some(folder) => Err(format!("{} keeps data", folder.path().display()).into()),
            None => Ok(()),
        },
        ["backup"] => backup(&own_folder()?).await,
        ["backup", "setup", path] => setup(&own_folder()?, Path::new(path), false).await,
        ["backup", "setup", path, "--key-stdin"] => {
            setup(&own_folder()?, Path::new(path), true).await
        }
        ["move", args @ ..] => {
            let (replacement, options) = match args {
                ["--to", directory, rest @ ..] => (Some(Path::new(directory)), rest),
                _ => (None, args),
            };
            if !options
                .iter()
                .all(|arg| matches!(*arg, "--yes" | "--key-stdin"))
            {
                return Err(USAGE.into());
            }
            let folder = own_folder()?;
            let warning = if replacement.is_some() {
                "Only redirect an unfinished export if no other Server received it. Keep the original until the new Server is verified. Use a complete original if available. Never restore twice."
            } else {
                "Sync every Device and resolve pending changes. Keep a fresh ordinary backup on a different drive. This permanently stops the old Server. Transfer to ONE new computer only."
            };
            confirm(options.contains(&"--yes"), warning)?;
            let key = read_key(options.contains(&"--key-stdin"))?;
            let file = backup::move_stopped(&folder, &key, replacement).await?;
            if file.extension().is_some_and(|ext| ext == "used") {
                println!("Server retired. The new computer already claimed this move. Finish there and verify its new address on each Device.");
            } else {
                println!("Server retired. Keep the original filename. This file cannot be reissued. Run bittery restore FILE --move on the new computer with {}. Verify its new address on each Device.", file.display());
            }
            Ok(())
        }
        ["restore", file, options @ ..]
            if options
                .iter()
                .all(|arg| matches!(*arg, "--move" | "--yes" | "--key-stdin")) =>
        {
            restore(&own_folder()?, Path::new(file), options).await
        }
        _ => Err(USAGE.into()),
    }
}

/// The folder, if the database is in it as well.
fn own_folder() -> Result<DataFolder, Failure> {
    if is_set("DATABASE_URL") {
        return Err("DATABASE_URL names a database of your own. Back it up and restore it there, together with your file storage.".into());
    }
    DataFolder::from_env().ok_or_else(|| "BITTERY_DATA_DIR names no folder.".into())
}

async fn address() -> Result<(), Failure> {
    let config = match DataFolder::from_env() {
        Some(folder) => config_of_a_start(&folder).await?,
        None => Config::from_env()?,
    };
    let address = door::device_address(&config.server);
    if config.server.tls_spki_sha256.is_some() {
        use qrcode::{render::unicode::Dense1x2, QrCode};
        // Explicit black on white also works in a dark terminal.
        let code = QrCode::new(address.as_bytes())?
            .render::<Dense1x2>()
            .build();
        eprintln!("Scan in Bittery. Keep this code and the link private.");
        for row in code.lines() {
            eprintln!("\x1b[30;47m{row}\x1b[0m");
        }
    } else if config.server.web_app_url == crate::config::ADDRESS_ON_THIS_COMPUTER {
        eprintln!("This address only works on this computer. For other devices, set BITTERY_HTTPS_URL to the reachable address (for example https://192.168.1.20:3000) and publish the port on that private network.");
    }
    println!("{address}");
    Ok(())
}

/// A restore replaces the door and TLS key together under the work lock.
/// Release it between attempts so a concurrent first start can create both.
async fn config_of_a_start(folder: &DataFolder) -> Result<Config, Failure> {
    for attempt in 0..300 {
        if attempt != 0 {
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        if folder.path().try_exists()? {
            let lock = std::fs::File::create(folder.work_lock())?;
            match lock.try_lock() {
                Ok(()) => {}
                Err(std::fs::TryLockError::WouldBlock) => continue,
                Err(std::fs::TryLockError::Error(error)) => return Err(error.into()),
            }
            if folder.restore().try_exists()? {
                return Err("Finish the pending restore before showing the address.".into());
            }
            if backup::is_retired(folder.path()) {
                return Err("This Server has moved. Use the address on the new computer.".into());
            }
            if let Some(secrets) = folder.read_secrets()? {
                let mut config = Config::from_env_and_folder(folder, &secrets)?;
                if !config.server.direct_https {
                    return Ok(config);
                }
                if folder.path().join(https::KEY).try_exists()? {
                    config.server.tls_spki_sha256 = Some(https::public_pin(folder)?);
                    return Ok(config);
                }
            }
        }
    }
    Err("The Server address is not ready. Check the Server log.".into())
}

fn read_key(from_stdin: bool) -> Result<Zeroizing<String>, Failure> {
    if from_stdin {
        if std::io::stdin().is_terminal() {
            return Err("Omit --key-stdin at a terminal.".into());
        }
        let mut key = Zeroizing::new(String::new());
        std::io::stdin().read_line(&mut key)?;
        Ok(key)
    } else {
        Ok(Zeroizing::new(rpassword::prompt_password(
            "Backup key (hidden): ",
        )?))
    }
}

fn confirm(yes: bool, warning: &str) -> Result<(), Failure> {
    if yes {
        return Ok(());
    }
    eprintln!("{warning}");
    if !std::io::stdin().is_terminal() {
        return Err("Nothing was changed. Add --yes to confirm.".into());
    }
    eprint!("Type yes to continue: ");
    std::io::stderr().flush()?;
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer)?;
    if answer.trim() == "yes" {
        Ok(())
    } else {
        Err("Nothing was changed.".into())
    }
}

async fn setup(folder: &DataFolder, directory: &Path, from_stdin: bool) -> Result<(), Failure> {
    let key = if from_stdin {
        read_key(true)?
    } else {
        if !std::io::stderr().is_terminal() || !std::io::stdin().is_terminal() {
            return Err("Use a trusted interactive terminal (docker exec -it).".into());
        }
        let key = backup::new_backup_key();
        eprintln!("Write this backup key on paper. Keep it separate from the files and your Emergency Kit. It cannot be shown again. Clear the terminal history afterwards.\n{}", key.as_str());
        loop {
            let copy = read_key(false)?;
            if copy.trim() == key.as_str() {
                break;
            }
            if copy.trim().is_empty() {
                return Err("Setup cancelled.".into());
            }
            eprintln!("The copy did not match. Try again or leave the answer empty to cancel.");
        }
        key
    };
    let file = backup::configure(folder, directory, &key).await?;
    println!(
        "Automatic backups enabled. First verified file: {}",
        file.display()
    );
    coverage();
    Ok(())
}

async fn backup(folder: &DataFolder) -> Result<(), Failure> {
    let file = backup::manual(folder).await?;
    println!("Verified encrypted backup: {}", file.display());
    coverage();
    Ok(())
}

fn coverage() {
    if is_set("BITTERY_STORAGE_ENDPOINT") {
        println!("Attachments and pictures lie with your storage service and are not in it.");
    }
    if is_set("JWT_SECRET") || is_set("BITTERY_DOOR_KEY") {
        println!("The secrets that you have set yourself are not in it. Keep them as well.");
    }
}

async fn restore(folder: &DataFolder, file: &Path, options: &[&str]) -> Result<(), Failure> {
    let runs = folder.is_in_use();
    // Without a Server nobody has made the folder ready.
    let _taken = if runs {
        None
    } else {
        let taken = folder.take()?;
        let _alone = folder.work_alone_async().await?;
        folder.make_ready()?;
        Some(taken)
    };
    if !file.exists() {
        return Err(format!(
            "There is no file {}. Check the path and reconnect the drive with the backup.",
            file.display()
        )
        .into());
    }
    let moving = options.contains(&"--move");
    let update = file.is_dir();
    let warning = if moving {
        "Only continue after the old Server has stopped forever. This consumes the move file and preserves access."
    } else if update {
        "This rolls back the database and files. Later changes are lost."
    } else {
        "This replaces the Server. Later changes are lost. Secrets and HTTPS identity change. Pair each Device again from a trusted source."
    };
    confirm(options.contains(&"--yes"), warning)?;
    let about = if update && !moving {
        backup::prepare_update(folder, file, runs)?
    } else {
        let key = read_key(options.contains(&"--key-stdin"))?;
        backup::prepare_file(folder, file, &key, moving, runs)?
    };
    if !update {
        if moving {
            println!("Keep the old Server off. Verify the new address on every Device.");
        } else {
            println!("Use bittery address after startup. Verify, pair again and sign in on every Device. Review accounts and memberships before opening access.");
        }
        println!("Set up automatic backups again on this computer.");
    }
    if !runs {
        println!(
            "The backup from Bittery {} lies ready. Start Bittery now, and it takes it over.",
            about.release
        );
        return Ok(());
    }
    println!(
        "Bittery starts anew with the backup from Bittery {}.",
        about.release
    );
    let mut absent = 0;
    while folder.restore().exists() {
        if folder.is_in_use() {
            absent = 0;
        } else {
            absent += 1;
        }
        if absent >= 25 {
            return Err("The restore is staged but the Server stopped. Check its settings and start it again to finish.".into());
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    if let Ok(why) = std::fs::read_to_string(folder.restore_failed()) {
        return Err(why.into());
    }
    println!(
        "The backup is restored. Review people removed since the backup before opening access."
    );
    Ok(())
}

#[cfg(test)]
#[tokio::test(start_paused = true)]
async fn pairing_stops_waiting_for_a_busy_backup_drive() {
    let folder = super::tests::TestFolder::ready();
    let busy = folder.work_alone().unwrap();
    let read = tokio::time::timeout(Duration::from_secs(65), config_of_a_start(&folder)).await;
    drop(busy);
    assert!(matches!(read, Ok(Err(_))));
}
