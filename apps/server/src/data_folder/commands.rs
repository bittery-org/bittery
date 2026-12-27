//! What somebody types beside a running Bittery: `docker exec bittery bittery backup`.
use std::{
    io::{IsTerminal, Write},
    path::Path,
    time::Duration,
};

use super::{backup, is_set, DataFolder, Failure, Secrets};
use crate::{config::Config, domains::door};

const USAGE: &str = "Usage: bittery [COMMAND]

Without a command it starts the Server.

  address               Show the private address and pairing QR code when pinned
  backup                Write the database, the files and the secrets into one file
  restore NAME [--yes]  Go back to a backup, a file or a folder. --yes asks nothing";

pub async fn run(arguments: &[String]) -> Result<(), Failure> {
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match arguments[..] {
        ["address"] => address().await,
        // `deploy/container/start.sh` asks this, so that the answer is the one of the Server.
        ["keeps-nothing"] => match DataFolder::from_env() {
            Some(folder) => Err(format!("{} keeps data", folder.path().display()).into()),
            None => Ok(()),
        },
        ["backup"] => backup(&own_folder()?).await,
        ["restore", file] => restore(&own_folder()?, Path::new(file), false).await,
        ["restore", file, "--yes"] => restore(&own_folder()?, Path::new(file), true).await,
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
        Some(folder) => {
            let secrets = secrets_of_a_start(&folder).await?;
            let mut config = Config::from_env_and_folder(&folder, &secrets)?;
            if config.server.direct_https {
                config.server.tls_spki_sha256 = Some(super::https::public_pin(&folder).await?);
            }
            config
        }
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

/// Right after `docker run` the first start is still at work.
async fn secrets_of_a_start(folder: &DataFolder) -> Result<Secrets, Failure> {
    for _ in 0..300 {
        if let Some(secrets) = folder.read_secrets()? {
            return Ok(secrets);
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    Err("Bittery has not come to its first start yet. Look at its log.".into())
}

async fn backup(folder: &DataFolder) -> Result<(), Failure> {
    if !folder.is_in_use() {
        return Err("Bittery does not run. Start it, then repeat this command. While it stands still, a copy of the whole data folder is a backup as well.".into());
    }
    let file = backup::make(folder)
        .await
        .map_err(|error| format!("There is no new backup. {error}"))?;
    println!("The backup is there: {}", file.display());
    println!("Whoever has it can reach this Bittery. Keep a copy on another computer, where only you can read it.");
    if is_set("BITTERY_STORAGE_ENDPOINT") {
        println!("Attachments and pictures lie with your storage service and are not in it.");
    }
    if is_set("JWT_SECRET") || is_set("BITTERY_DOOR_KEY") {
        println!("The secrets that you have set yourself are not in it. Keep them as well.");
    }
    Ok(())
}

async fn restore(folder: &DataFolder, file: &Path, is_sure: bool) -> Result<(), Failure> {
    let runs = folder.is_in_use();
    // Without a Server nobody has made the folder ready.
    let _taken = if runs {
        None
    } else {
        let taken = folder.take()?;
        let _alone = folder.work_alone()?;
        folder.make_ready()?;
        Some(taken)
    };
    if !file.exists() {
        return Err(format!(
            "There is no file {}. The backups are in {}.",
            file.display(),
            folder.backups().display()
        )
        .into());
    }
    if !is_sure {
        println!("This replaces everything in this Bittery with the backup. What came later is gone on the Server.");
        if !std::io::stdin().is_terminal() {
            return Err("Nothing was changed. Add --yes if you want that.".into());
        }
        print!("Type yes to go on: ");
        std::io::stdout().flush()?;
        let mut answer = String::new();
        std::io::stdin().read_line(&mut answer)?;
        if answer.trim() != "yes" {
            return Err("Nothing was changed.".into());
        }
    }
    let about = backup::prepare(folder, file, runs)?;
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
    while folder.restore().exists() {
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    if let Ok(why) = std::fs::read_to_string(folder.restore_failed()) {
        return Err(why.into());
    }
    println!("The backup is restored. Every device asks for the master password once.");
    println!("People that you have removed since the backup are back, and so are share links that had ended. Remove those people and end those links once more.");
    Ok(())
}
