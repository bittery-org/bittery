//! Where the app and its native host meet: a socket in a private folder, or a named pipe on Windows. Both
//! sides check who is at the other end before they say anything.

// The app and its native host each use one half of this.
#![allow(dead_code, unused_imports)]

use super::peer;
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    io,
    path::{Path, PathBuf},
};

pub use system::{connect, Listener};

/// Every installation has a place of its own, so that a test build never meets the installed app.
fn name(native_host: &Path) -> String {
    let mut hasher = DefaultHasher::new();
    native_host.hash(&mut hasher);
    // On Windows a name is there for everybody at the computer.
    std::env::var_os("USERNAME").hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

#[cfg(unix)]
mod system {
    use super::*;
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    use tokio::net::{UnixListener, UnixStream};

    pub struct Listener {
        listener: UnixListener,
        socket: PathBuf,
        native_host: PathBuf,
    }

    impl Listener {
        /// `native_host` is the only program that may connect.
        pub fn open(native_host: &Path) -> io::Result<Self> {
            let folder = folder();
            make_private(&folder)?;
            let socket = folder.join(name(native_host));
            // Left behind by a process that ended without a word. There is only one app at a time.
            match std::fs::remove_file(&socket) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                _ => {}
            }
            Ok(Self {
                listener: UnixListener::bind(&socket)?,
                socket,
                native_host: native_host.to_owned(),
            })
        }

        /// Waits for the next one. An error is about this one alone.
        pub async fn accept(&mut self) -> io::Result<UnixStream> {
            let (stream, _) = self.listener.accept().await?;
            check(&stream, std::slice::from_ref(&self.native_host))?;
            Ok(stream)
        }
    }

    impl Drop for Listener {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.socket);
        }
    }

    /// Fails while the app does not run.
    pub async fn connect(native_host: &Path) -> io::Result<UnixStream> {
        let stream = dial(native_host).await?;
        check(&stream, &peer::apps_of(native_host))?;
        Ok(stream)
    }

    pub(super) async fn dial(native_host: &Path) -> io::Result<UnixStream> {
        UnixStream::connect(folder().join(name(native_host))).await
    }

    fn check(stream: &UnixStream, expected: &[PathBuf]) -> io::Result<()> {
        let other = stream.peer_cred()?;
        let process = other.pid().and_then(|process| u32::try_from(process).ok());
        match process {
            Some(process) if other.uid() == own_user() => peer::check(process, expected),
            _ => Err(io::ErrorKind::PermissionDenied.into()),
        }
    }

    fn own_user() -> u32 {
        // SAFETY: it takes nothing and cannot fail.
        unsafe { libc::geteuid() }
    }

    /// The folder for temporary files, because a socket has room for only 104 letters on a Mac. A browser
    /// may start the host without `XDG_RUNTIME_DIR`, so that one is not used.
    fn folder() -> PathBuf {
        std::env::temp_dir().join(format!("bittery-{}", own_user()))
    }

    /// Somebody else may have made it first where everybody can write. Then it is not used.
    pub(super) fn make_private(folder: &Path) -> io::Result<()> {
        match std::fs::DirBuilder::new().mode(0o700).create(folder) {
            Err(error) if error.kind() != io::ErrorKind::AlreadyExists => return Err(error),
            _ => {}
        }
        // This does not follow a link.
        let found = std::fs::symlink_metadata(folder)?;
        if !found.is_dir() || found.uid() != own_user() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700))
    }
}

#[cfg(windows)]
mod system {
    use super::*;
    use std::os::windows::io::AsRawHandle;
    use tokio::net::windows::named_pipe::{
        ClientOptions, NamedPipeClient, NamedPipeServer, ServerOptions,
    };
    use windows_sys::Win32::{
        Foundation::{LocalFree, HANDLE},
        Security::{
            Authorization::{
                ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
            },
            SECURITY_ATTRIBUTES,
        },
        System::Pipes::{GetNamedPipeClientProcessId, GetNamedPipeServerProcessId},
    };

    /// Full access for the system and for whoever owns the pipe, which is the person who runs the app.
    /// Nobody else gets in, also nobody from another computer.
    const ONLY_THE_OWNER: &str = "D:P(D;;GA;;;NU)(A;;GA;;;SY)(A;;GA;;;OW)";

    pub struct Listener {
        next: NamedPipeServer,
        native_host: PathBuf,
    }

    impl Listener {
        /// `native_host` is the only program that may connect. Fails when somebody else has the name.
        pub fn open(native_host: &Path) -> io::Result<Self> {
            Ok(Self {
                next: pipe(native_host, true)?,
                native_host: native_host.to_owned(),
            })
        }

        /// Waits for the next one. An error is about this one alone.
        pub async fn accept(&mut self) -> io::Result<NamedPipeServer> {
            let connected = self.next.connect().await;
            // The next one has to be there before this one goes, or somebody else takes the name.
            let stream = std::mem::replace(&mut self.next, pipe(&self.native_host, false)?);
            connected?;
            let mut process = 0;
            // SAFETY: the pipe is open for as long as `stream` lives.
            let worked = unsafe {
                GetNamedPipeClientProcessId(stream.as_raw_handle() as HANDLE, &mut process)
            };
            if worked == 0 {
                return Err(io::Error::last_os_error());
            }
            peer::check(process, std::slice::from_ref(&self.native_host))?;
            Ok(stream)
        }
    }

    /// Fails while the app does not run.
    pub async fn connect(native_host: &Path) -> io::Result<NamedPipeClient> {
        // Without the right to act for the person, which a pipe otherwise gives to its server.
        let stream = ClientOptions::new().open(address(native_host))?;
        let mut process = 0;
        // SAFETY: as above.
        let worked =
            unsafe { GetNamedPipeServerProcessId(stream.as_raw_handle() as HANDLE, &mut process) };
        if worked == 0 {
            return Err(io::Error::last_os_error());
        }
        peer::check(process, &peer::apps_of(native_host))?;
        Ok(stream)
    }

    fn address(native_host: &Path) -> String {
        format!(r"\\.\pipe\bittery-{}", name(native_host))
    }

    fn pipe(native_host: &Path, is_first: bool) -> io::Result<NamedPipeServer> {
        let wide: Vec<u16> = ONLY_THE_OWNER.encode_utf16().chain([0]).collect();
        let mut descriptor = std::ptr::null_mut();
        // SAFETY: the text ends with a zero, and the system writes one pointer.
        let worked = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                wide.as_ptr(),
                SDDL_REVISION_1,
                &mut descriptor,
                std::ptr::null_mut(),
            )
        };
        if worked == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor,
            bInheritHandle: 0,
        };
        // SAFETY: the attributes and their descriptor live until the pipe is made.
        let made = unsafe {
            ServerOptions::new()
                .first_pipe_instance(is_first)
                .create_with_security_attributes_raw(
                    address(native_host),
                    std::ptr::addr_of_mut!(attributes).cast(),
                )
        };
        // SAFETY: the system made it with `LocalAlloc`, and nobody uses it any more.
        unsafe { LocalFree(descriptor) };
        made
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::system::{dial, make_private};
    use super::*;
    use std::os::unix::fs::{symlink, PermissionsExt};

    #[test]
    fn nobody_else_can_look_into_the_folder() {
        let place = tempfile::tempdir().unwrap();
        let mode = |folder: &Path| std::fs::metadata(folder).unwrap().permissions().mode() & 0o777;
        let new = place.path().join("new");
        make_private(&new).unwrap();
        assert_eq!(mode(&new), 0o700);

        let open = place.path().join("open");
        std::fs::create_dir(&open).unwrap();
        std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o777)).unwrap();
        make_private(&open).unwrap();
        assert_eq!(mode(&open), 0o700);

        let link = place.path().join("link");
        symlink(&open, &link).unwrap();
        make_private(&link).unwrap_err();
    }

    #[tokio::test]
    async fn another_program_of_the_same_person_is_refused() {
        // Both ends are this test, which is neither the app nor its native host.
        let elsewhere = tempfile::tempdir().unwrap();
        let native_host = elsewhere.path().join("bittery-native-host");
        let mut listener = Listener::open(&native_host).unwrap();
        let (accepted, _other) = tokio::join!(listener.accept(), dial(&native_host));
        let refused = accepted.unwrap_err().kind();
        assert_eq!(refused, io::ErrorKind::PermissionDenied);
        let refused = connect(&native_host).await.unwrap_err().kind();
        assert_eq!(refused, io::ErrorKind::PermissionDenied);

        let own = std::env::current_exe().unwrap();
        let mut listener = Listener::open(&own).unwrap();
        let (accepted, _other) = tokio::join!(listener.accept(), dial(&own));
        accepted.unwrap();
    }

    #[tokio::test]
    async fn nothing_is_left_after_the_app() {
        let elsewhere = tempfile::tempdir().unwrap();
        let native_host = elsewhere.path().join("bittery-native-host");
        drop(Listener::open(&native_host).unwrap());
        let refused = connect(&native_host).await.unwrap_err();
        assert_eq!(refused.kind(), io::ErrorKind::NotFound);
    }
}
