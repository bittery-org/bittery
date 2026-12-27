//! The Server starts the PostgreSQL from the image or from the installed Desktop app.
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{self, ExitStatus, Stdio},
    time::Duration,
};

#[cfg(unix)]
use sha2::{Digest, Sha256};
use sqlx::{Connection, PgConnection};
#[cfg(unix)]
use tokio::process::Child;
use tokio::process::Command;
use tracing::{info, warn};
#[cfg(windows)]
use windows::Child;

use super::{check_private, own_user, private_folder, sync_folder, DataFolder, Failure};

mod desktop;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub(super) use windows::WindowsDatabase;

const USER: &str = "bittery";
/// `initdb` makes it, so there is no step of our own that could be missing.
const DATABASE: &str = "postgres";
/// Docker ends everything ten seconds after it has asked for the end.
const STOP_SECONDS: &str = "4";
/// A busy disk may take a while to finish the first checkpoint after creating a database.
const DESKTOP_STOP_SECONDS: &str = "30";

pub(crate) struct OwnPostgres {
    process: Child,
    folder: DataFolder,
}

impl OwnPostgres {
    /// Whoever calls this has taken the folder. Makes the database at the first start and answers once it does.
    pub(crate) async fn start(folder: &DataFolder) -> Result<Self, Failure> {
        if own_user() == Some(0) {
            return Err("Bittery does not run its database as root, and PostgreSQL would refuse that. Leave out --user, or name the user that owns your folder, for example: --user 1000:1000".into());
        }
        #[cfg(unix)]
        {
            let sockets = socket_folder(folder);
            private_folder(&sockets)?;
            check_private(&sockets)?;
        }
        #[cfg(windows)]
        WindowsDatabase::prepare(folder)?;
        let data = folder.postgres();
        if let Some(bin) = &folder.bin {
            desktop::prepare(folder, bin).await?;
        } else {
            if !PgConnection::connect(&url(folder))
                .await
                .is_err_and(|error| matches!(error, sqlx::Error::Io(_)))
                && !stop(folder, &data).await
            {
                return Err("The PostgreSQL of an earlier start did not end.".into());
            }
            // A container ends all its processes together. After a power loss a process in a new container
            // may have the old one's number, so PostgreSQL's own check would refuse to start.
            if let Err(error) = fs::remove_file(data.join("postmaster.pid")) {
                if error.kind() != io::ErrorKind::NotFound {
                    return Err(error.into());
                }
            }
        }
        if !data.try_exists()? {
            let new = folder
                .unfinished()
                .join(format!("postgres-{:016x}", rand::random::<u64>()));
            create(folder, &new).await?;
            fs::rename(new, &data)?;
            sync_folder(folder.path())?;
        }
        #[cfg(unix)]
        let process = Command::from(program(folder, "postgres"))
            .arg("-D")
            .arg(&data)
            // Ctrl+C in a terminal is for the Server, which ends the database after itself.
            .process_group(0)
            .args(["-c", "listen_addresses=", "-p", "5432"])
            .arg("-c")
            .arg(format!(
                "unix_socket_directories={}",
                socket_folder(folder).display()
            ))
            .args([
                "-c",
                "unix_socket_permissions=0700",
                "-c",
                "log_checkpoints=off",
            ])
            .spawn()
            .map_err(not_there)?;
        #[cfg(windows)]
        let process = windows::Child::start(folder).await?;
        let mut postgres = Self {
            process,
            folder: folder.clone(),
        };
        postgres.wait_until_it_answers().await?;
        Ok(postgres)
    }

    /// After a crash it first repairs itself, and nobody knows how long that takes. So there is no limit.
    async fn wait_until_it_answers(&mut self) -> Result<(), Failure> {
        let address = url(&self.folder);
        for tries in 1_u32.. {
            if let Some(status) = self.process.try_wait()? {
                return Err(
                    format!("PostgreSQL has ended ({status}). Its lines above say why.").into(),
                );
            }
            // Never send the database password to a port that somebody else took first.
            if self
                .process
                .id()
                .is_some_and(|id| status(&self.folder.postgres()) == Some((id, true)))
            {
                PgConnection::connect(&address).await?.close().await?;
                return Ok(());
            }
            if tries % 100 == 0 {
                info!("Still waiting for the database");
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        unreachable!("the loop ends with an answer")
    }

    fn has_pid_file(&self) -> bool {
        self.process
            .id()
            .is_some_and(|id| pid(&self.folder.postgres()) == Some(id))
    }

    /// Only returns when PostgreSQL has ended by itself.
    pub(crate) async fn ended(&mut self) -> io::Result<ExitStatus> {
        self.process.wait().await
    }

    /// Everything that was confirmed is on the disk anyway. This only spares the next start the repair.
    pub(crate) async fn stop(mut self) {
        if self.has_pid_file() && stop(&self.folder, &self.folder.postgres()).await {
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
            let stopped = self.has_pid_file()
                && program(&self.folder, "pg_ctl")
                    .args(["stop", "--silent", "--mode=immediate"])
                    .args(["--timeout", STOP_SECONDS, "--pgdata"])
                    .arg(self.folder.postgres())
                    .status()
                    .is_ok_and(|status| status.success());
            // In its first moment it cannot be asked yet.
            if !stopped {
                if let Err(error) = self.process.start_kill() {
                    warn!("Could not stop PostgreSQL: {error}");
                }
            }
            // start_kill only sends the signal. Keep the folder lock until the child is reaped,
            // even if startup was cancelled before it created postmaster.pid.
            while matches!(self.process.try_wait(), Ok(None)) {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }
}

fn pid(data: &Path) -> Option<u32> {
    status(data).map(|(id, _)| id)
}

/// Only read the two ASCII fields. The path in this file may use another encoding.
fn status(data: &Path) -> Option<(u32, bool)> {
    let file = fs::read(data.join("postmaster.pid")).ok()?;
    let mut lines = file.split(|&byte| byte == b'\n');
    let id = std::str::from_utf8(lines.next()?)
        .ok()?
        .trim()
        .parse()
        .ok()?;
    // PostgreSQL records "ready" on line eight after opening its socket and replaying the log.
    let ready = lines
        .nth(6)
        .is_some_and(|line| line.trim_ascii() == b"ready");
    Some((id, ready))
}

async fn stop(folder: &DataFolder, data: &Path) -> bool {
    let seconds = if folder.is_desktop() {
        DESKTOP_STOP_SECONDS
    } else {
        STOP_SECONDS
    };
    Command::from(program(folder, "pg_ctl"))
        .args(["stop", "--silent", "--mode=fast", "--timeout", seconds])
        .arg("--pgdata")
        .arg(data)
        .status()
        .await
        .is_ok_and(|status| status.success())
}

async fn create(folder: &DataFolder, new: &Path) -> Result<(), Failure> {
    info!("Making a new database in {}", folder.path().display());
    let mut init = Command::from(program(folder, "initdb"));
    if folder.is_desktop() {
        init.current_dir(new.parent().expect("a new database has a parent folder"));
    }
    #[cfg(unix)]
    // Nobody but this user can open the folder with the socket, and no TCP connection is accepted.
    init.args(["--auth-local=trust", "--auth-host=reject"]);
    #[cfg(windows)]
    init.args(["--auth=scram-sha-256", "--pwfile"])
        .arg(folder.password_file());
    let made = init
        .arg("--pgdata")
        .arg(new)
        .arg(format!("--username={USER}"))
        .args(["--encoding=UTF8", "--locale=C", "--data-checksums"])
        // The order of texts is part of PostgreSQL itself and does not change with the system around it.
        .args(["--locale-provider=builtin", "--builtin-locale=C.UTF-8"])
        .kill_on_drop(true)
        .output()
        .await
        .map_err(not_there)?;
    if !made.status.success() {
        let why = String::from_utf8_lossy(&made.stderr);
        return Err(format!("The database could not be made. {}", why.trim()).into());
    }
    Ok(())
}

fn not_there(error: io::Error) -> Failure {
    format!("PostgreSQL could not be started ({error}). Name a database in DATABASE_URL, or use the image that brings one.").into()
}

/// An installation of PostgreSQL on the computer must not change how the bundled one starts or where a dump goes.
fn program(folder: &DataFolder, name: &str) -> process::Command {
    program_at(folder.bin.as_deref(), name)
}

fn program_at(bin: Option<&Path>, name: &str) -> process::Command {
    let path = bin.map_or_else(|| PathBuf::from(name), |bin| bin.join(name));
    let mut program = process::Command::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        program.creation_flags(CREATE_NO_WINDOW);
    }
    if bin.is_some() {
        for (key, _) in std::env::vars_os() {
            if key.to_string_lossy().to_ascii_uppercase().starts_with("PG") {
                program.env_remove(key);
            }
        }
        // AppImage points this at its own libraries.
        program.env_remove("LD_LIBRARY_PATH");
    }
    program.stdin(Stdio::null());
    program
}

/// The socket needs a short path. On Desktop even TMPDIR may be longer than a socket name.
#[cfg(unix)]
fn socket_folder(folder: &DataFolder) -> PathBuf {
    let path = fs::canonicalize(folder.path()).unwrap_or_else(|_| folder.path().to_owned());
    let name = hex::encode(&Sha256::digest(path.as_os_str().as_encoded_bytes())[..8]);
    let root = if folder.is_desktop() {
        PathBuf::from("/tmp")
    } else {
        std::env::temp_dir()
    };
    root.join(format!("bittery-{name}"))
}

#[cfg(unix)]
pub(crate) fn url(folder: &DataFolder) -> String {
    let mut url = url::Url::parse(&format!(
        "postgres://{USER}@localhost:5432/{DATABASE}?sslmode=disable"
    ))
    .expect("a fixed address");
    url.query_pairs_mut()
        .append_pair("host", &socket_folder(folder).to_string_lossy());
    url.into()
}

#[cfg(windows)]
pub(crate) fn url(folder: &DataFolder) -> String {
    // The address command and the config tests run without starting a database.
    folder.database.get().map_or_else(
        || "postgres://127.0.0.1:0/postgres".into(),
        WindowsDatabase::url,
    )
}

/// A program of PostgreSQL that works with this database.
pub(crate) fn tool(name: &str, folder: &DataFolder) -> Command {
    let mut command = Command::from(program(folder, name));
    #[cfg(unix)]
    command
        .env("PGHOST", socket_folder(folder))
        .env("PGPORT", "5432");
    #[cfg(windows)]
    folder.database().connect(&mut command);
    command
        .env("PGUSER", USER)
        .env("PGDATABASE", DATABASE)
        .kill_on_drop(true);
    command
}

#[cfg(test)]
mod tests;
