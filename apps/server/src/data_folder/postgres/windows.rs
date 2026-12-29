//! SQLx has no Unix sockets on Windows. The database takes connections only on IPv4 loopback
//! and requires SCRAM with its own random password, kept in the user's data folder.
use super::{DataFolder, Failure, DATABASE, USER};
use std::{
    fs, io,
    net::TcpListener,
    os::windows::{
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::ExitStatusExt,
    },
    path::PathBuf,
    process::ExitStatus,
    time::Duration,
};
use tokio::process::Command;
use windows_sys::Win32::{
    Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT},
    System::Threading::{
        GetExitCodeProcess, OpenProcess, TerminateProcess, WaitForSingleObject,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    },
};

#[derive(Clone)]
pub(crate) struct WindowsDatabase {
    password: String,
    port: u16,
}

impl DataFolder {
    pub(super) fn password_file(&self) -> PathBuf {
        self.path().join("postgres-password")
    }

    pub(super) fn database(&self) -> &WindowsDatabase {
        self.database.get().expect("the database has started")
    }
}

impl WindowsDatabase {
    pub(super) fn prepare(folder: &DataFolder) -> Result<(), Failure> {
        let path = folder.password_file();
        if !path.try_exists()? && !folder.postgres().try_exists()? {
            let password = hex::encode(rand::random::<[u8; 32]>());
            crate::data_folder::write_whole(&path, &folder.unfinished(), password.as_bytes())?;
        }
        let password = fs::read_to_string(path)?;
        if password.len() != 64 || !password.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err("The database password is damaged.".into());
        }
        let port = TcpListener::bind(("127.0.0.1", 0))?.local_addr()?.port();
        folder.database.get_or_init(|| Self { password, port });
        Ok(())
    }

    pub(super) fn url(&self) -> String {
        format!(
            "postgres://{USER}:{}@127.0.0.1:{}/{DATABASE}?hostaddr=127.0.0.1&sslmode=disable",
            self.password, self.port
        )
    }

    pub(super) fn connect(&self, tool: &mut Command) {
        tool.env("PGHOST", "127.0.0.1")
            .env("PGPORT", self.port.to_string())
            .env("PGPASSWORD", &self.password);
    }

    pub(super) fn upgrade(&self, tool: &mut Command) {
        // Without the address where these databases listen, pg_upgrade waits for a connection forever.
        tool.env("PGHOST", "127.0.0.1")
            .env("PGPASSWORD", &self.password)
            .arg("--old-port")
            .arg(self.port.to_string())
            .arg("--new-port")
            .arg(self.port.to_string())
            .args([
                "--old-options=-c listen_addresses=127.0.0.1",
                "--new-options=-c listen_addresses=127.0.0.1",
            ]);
    }
}

/// pg_ctl starts postgres with a restricted token, also when the installer or CI runs
/// elevated. Keep a handle to the actual postmaster, not to the short-lived launcher.
pub(super) struct Child {
    id: u32,
    handle: OwnedHandle,
}

impl Child {
    pub(super) async fn start(folder: &DataFolder) -> Result<Self, Failure> {
        let data = folder.postgres();
        let port = folder.database().port;
        // An orphan that had only just started may have come to this folder after everybody else was ended.
        if super::pid(&data).is_some_and(super::desktop::is_postgres) {
            super::desktop::end_previous(folder, &data).await?;
        }
        // pg_ctl on Windows takes the file of a PostgreSQL that died seconds ago for the one of the new process.
        // PostgreSQL checks its shared memory without this file too.
        if let Err(error) = fs::remove_file(data.join("postmaster.pid")) {
            if error.kind() != io::ErrorKind::NotFound {
                return Err(error.into());
            }
        }
        // Don't release the folder lock between launching pg_ctl and acquiring the handle.
        let started = super::program(folder, "pg_ctl")
            .args(["start", "--silent", "--wait", "--timeout", "120", "--pgdata"])
            .arg(&data)
            .arg("-o")
            .arg(format!("-c listen_addresses=127.0.0.1 -c unix_socket_directories= -c log_checkpoints=off -p {port}"))
            .status()?;
        if started.success() {
            if let Some((id, true)) = super::status(&data) {
                let rights =
                    PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE;
                // SAFETY: OpenProcess returns a new, non-inheritable handle or NULL.
                let raw = unsafe { OpenProcess(rights, 0, id) };
                if !raw.is_null() {
                    // SAFETY: the successful call above transfers ownership to this object once.
                    let handle = unsafe { OwnedHandle::from_raw_handle(raw) };
                    return Ok(Self { id, handle });
                }
            }
        }
        // pg_ctl may time out while the postmaster is still in recovery.
        super::desktop::end_previous(folder, &data).await?;
        Err("Could not start and monitor the bundled PostgreSQL".into())
    }

    pub(super) fn id(&self) -> Option<u32> {
        Some(self.id)
    }

    pub(super) fn try_wait(&self) -> io::Result<Option<ExitStatus>> {
        let handle = self.handle.as_raw_handle();
        // SAFETY: the process handle lives throughout both calls and code is writable.
        unsafe {
            let mut code = 0;
            match WaitForSingleObject(handle, 0) {
                WAIT_TIMEOUT => Ok(None),
                WAIT_OBJECT_0 if GetExitCodeProcess(handle, &mut code) != 0 => {
                    Ok(Some(ExitStatus::from_raw(code)))
                }
                _ => Err(io::Error::last_os_error()),
            }
        }
    }

    pub(super) async fn wait(&mut self) -> io::Result<ExitStatus> {
        loop {
            if let Some(status) = self.try_wait()? {
                return Ok(status);
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    }

    pub(super) fn start_kill(&self) -> io::Result<()> {
        // SAFETY: the handle still belongs to this postmaster even if its PID is reused.
        if unsafe { TerminateProcess(self.handle.as_raw_handle(), 1) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    #[cfg(test)]
    pub(super) async fn kill(&mut self) -> io::Result<()> {
        self.start_kill()?;
        self.wait().await.map(|_| ())
    }
}
