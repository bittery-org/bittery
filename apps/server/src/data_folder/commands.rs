//! What somebody types beside a running Bittery: `docker exec bittery bittery backup`.
use std::{
    io::{IsTerminal, Write},
    path::Path,
    time::Duration,
};

use super::{backup, DataFolder, Failure};
use crate::{config::Config, domains::door};

const USAGE: &str = "Usage: bittery [COMMAND]

Without a command it starts the Server.

  address               Show the whole address. Its last part is secret
  backup                Write the database, the files and the secrets into one file
  restore FILE [--yes]  Go back to a backup. --yes asks nothing";

pub async fn run(arguments: &[String]) -> Result<(), Failure> {
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match arguments[..] {
        ["address"] => address(),
        ["backup"] => backup(&own_folder()?).await,
        ["restore", file] => restore(&own_folder()?, Path::new(file), false).await,
        ["restore", file, "--yes"] => restore(&own_folder()?, Path::new(file), true).await,
        _ => Err(USAGE.into()),
    }
}

/// The folder, if the database is in it as well.
fn own_folder() -> Result<DataFolder, Failure> {
    if std::env::var("DATABASE_URL").is_ok_and(|url| !url.trim().is_empty()) {
        return Err("DATABASE_URL names a database of your own. Back it up and restore it there, together with your file storage.".into());
    }
    DataFolder::from_env().ok_or_else(|| "BITTERY_DATA_DIR names no folder.".into())
}

fn address() -> Result<(), Failure> {
    let config = match DataFolder::from_env() {
        Some(folder) => {
            let secrets = folder.read_secrets()?;
            let secrets = secrets.ok_or("Bittery has not been started with this folder yet.")?;
            Config::from_env_and_folder(&folder, &secrets)?
        }
        None => Config::from_env()?,
    };
    println!("{}", door::whole_address(&config.server));
    Ok(())
}

async fn backup(folder: &DataFolder) -> Result<(), Failure> {
    if !folder.is_in_use() {
        return Err("Bittery does not run. Start it, then repeat this command. While it stands still, a copy of the whole data folder is a backup as well.".into());
    }
    let file = backup::make(folder).await?;
    println!("The backup is there: {}", file.display());
    println!("It holds the secrets of this Bittery. Keep a copy on another computer, where only you can read it.");
    if std::env::var("BITTERY_STORAGE_ENDPOINT").is_ok_and(|url| !url.trim().is_empty()) {
        println!("Attachments and pictures lie with your storage provider and are not in it.");
    }
    Ok(())
}

async fn restore(folder: &DataFolder, file: &Path, is_sure: bool) -> Result<(), Failure> {
    let runs = folder.is_in_use();
    // Without a Server nobody has made the folder ready.
    let _taken = if runs { None } else { Some(folder.take()?) };
    if !file.is_file() {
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
    let about = backup::prepare(folder, file)?;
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
