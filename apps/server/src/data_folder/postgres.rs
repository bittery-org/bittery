//! The PostgreSQL that the Server starts itself. Its programs are in the `PATH`.
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{ExitStatus, Stdio},
    time::Duration,
};

use sha2::{Digest, Sha256};
use sqlx::{Connection, PgConnection};
use tokio::process::{Child, Command};
use tracing::{info, warn};

use super::{own_user, private_folder, sync_folder, DataFolder, Failure};

const USER: &str = "bittery";
/// `initdb` makes it, so there is no step of our own that could be missing.
const DATABASE: &str = "postgres";
/// Docker ends everything ten seconds after it has asked for the end.
const STOP_SECONDS: &str = "4";

pub(crate) struct OwnPostgres {
    process: Child,
    folder: PathBuf,
}

impl OwnPostgres {
    /// Whoever calls this has taken the folder. Makes the database at the first start and answers once it does.
    pub(crate) async fn start(folder: &DataFolder) -> Result<Self, Failure> {
        if own_user() == Some(0) {
            return Err("Bittery does not run its database as root, and PostgreSQL would refuse that. Leave out --user, or name the user that owns your folder, for example: --user 1000:1000".into());
        }
        let data = folder.postgres();
        if !data.exists() {
            create(folder).await?;
        }
        // One that a killed Server left behind still works in the folder. In a container it ends together with it.
        let nobody_answers = |error: &sqlx::Error| matches!(error, sqlx::Error::Io(_));
        if !PgConnection::connect(&url(folder))
            .await
            .is_err_and(|error| nobody_answers(&error))
            && !stop(&data).await
        {
            return Err(
                "The PostgreSQL of an earlier start still works in this folder and does not end."
                    .into(),
            );
        }
        // Left behind when the power failed. PostgreSQL would look whether a process has the number in it, and in a
        // container another one easily does. Nobody works here any more.
        match fs::remove_file(data.join("postmaster.pid")) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        let sockets = socket_folder(folder);
        private_folder(&sockets)?;
        let mut program = Command::new("postgres");
        // Ctrl+C in a terminal is for the Server, which ends the database after itself.
        #[cfg(unix)]
        program.process_group(0);
        let process = program
            .arg("-D")
            .arg(&data)
            .args(["-c", "listen_addresses="])
            .arg("-c")
            .arg(format!("unix_socket_directories={}", sockets.display()))
            .args(["-c", "unix_socket_permissions=0700"])
            .args(["-c", "log_checkpoints=off"])
            .stdin(Stdio::null())
            .spawn()
            .map_err(not_there)?;
        let mut postgres = Self {
            process,
            folder: data,
        };
        postgres.wait_until_it_answers(&url(folder)).await?;
        Ok(postgres)
    }

    /// After a crash it first repairs itself, and nobody knows how long that takes. So there is no limit.
    async fn wait_until_it_answers(&mut self, url: &str) -> Result<(), Failure> {
        for tries in 1_u32.. {
            if let Some(status) = self.process.try_wait()? {
                return Err(format!(
                    "PostgreSQL has ended ({status}). Its lines above say why. Nothing was changed."
                )
                .into());
            }
            if let Ok(connection) = PgConnection::connect(url).await {
                let _ = connection.close().await;
                return Ok(());
            }
            if tries % 100 == 0 {
                info!("Still waiting for the database");
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        unreachable!("the loop ends with an answer")
    }

    /// Only returns when PostgreSQL has ended by itself.
    pub(crate) async fn ended(&mut self) -> io::Result<ExitStatus> {
        self.process.wait().await
    }

    /// Everything that was confirmed is on the disk anyway. This only spares the next start the repair.
    pub(crate) async fn stop(mut self) {
        if stop(&self.folder).await {
            let _ = self.process.wait().await;
        } else {
            warn!("PostgreSQL did not end in time. It repairs itself at the next start");
        }
    }
}

impl Drop for OwnPostgres {
    /// Also when a start is broken off. Nobody else may take the folder while it still runs.
    fn drop(&mut self) {
        if matches!(self.process.try_wait(), Ok(None)) {
            let stopped = std::process::Command::new("pg_ctl")
                .args(["stop", "--silent", "--mode=immediate"])
                .args(["--timeout", STOP_SECONDS, "--pgdata"])
                .arg(&self.folder)
                .status();
            // In its first moment it cannot be asked yet.
            if !stopped.is_ok_and(|status| status.success()) {
                let _ = self.process.start_kill();
            }
        }
    }
}

async fn stop(data: &Path) -> bool {
    Command::new("pg_ctl")
        .args(["stop", "--silent", "--mode=fast", "--timeout", STOP_SECONDS])
        .arg("--pgdata")
        .arg(data)
        .status()
        .await
        .is_ok_and(|status| status.success())
}

/// In a folder beside it, so that a first start that breaks off leaves no half database.
async fn create(folder: &DataFolder) -> Result<(), Failure> {
    info!("Making a new database in {}", folder.path().display());
    let new = folder.unfinished().join("postgres");
    let made = Command::new("initdb")
        .arg("--pgdata")
        .arg(&new)
        .arg(format!("--username={USER}"))
        // Nobody but this user can open the folder with the socket, and there is no other way in.
        .args(["--auth=trust", "--encoding=UTF8", "--locale=C"])
        // The order of texts is part of PostgreSQL itself and does not change with the system around it.
        .args(["--locale-provider=builtin", "--builtin-locale=C.UTF-8"])
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .output()
        .await
        .map_err(not_there)?;
    if !made.status.success() {
        let why = String::from_utf8_lossy(&made.stderr);
        return Err(format!("The database could not be made. {}", why.trim()).into());
    }
    fs::rename(&new, folder.postgres())?;
    sync_folder(folder.path())?;
    Ok(())
}

fn not_there(error: io::Error) -> Failure {
    format!("PostgreSQL could not be started ({error}). Name a database in DATABASE_URL, or use the image that brings one.").into()
}

/// Not in the data folder: not every disk that Docker shares takes a socket, and its path may only be short.
fn socket_folder(folder: &DataFolder) -> PathBuf {
    let path = fs::canonicalize(folder.path()).unwrap_or_else(|_| folder.path().to_owned());
    let name = hex::encode(&Sha256::digest(path.as_os_str().as_encoded_bytes())[..8]);
    std::env::temp_dir().join(format!("bittery-{name}"))
}

pub(crate) fn url(folder: &DataFolder) -> String {
    let mut url = url::Url::parse(&format!("postgres://{USER}@localhost/{DATABASE}"))
        .expect("a fixed address");
    url.query_pairs_mut()
        .append_pair("host", &socket_folder(folder).to_string_lossy());
    url.into()
}

/// A program of PostgreSQL that works with this database.
pub(crate) fn tool(name: &str, folder: &DataFolder) -> Command {
    let mut command = Command::new(name);
    command
        .env("PGHOST", socket_folder(folder))
        .env("PGUSER", USER)
        .env("PGDATABASE", DATABASE)
        .stdin(Stdio::null())
        .kill_on_drop(true);
    command
}
