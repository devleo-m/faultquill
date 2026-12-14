//! Desktop-owned shortcuts, with one fixed local message and no network listener.
use std::{
    fs::{self, File, OpenOptions},
    io::ErrorKind,
    os::unix::{
        fs::{DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt},
        net::UnixDatagram,
    },
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use tauri::Emitter;

const MESSAGE: &[u8] = b"capture-v1";
const EVENT: &str = "faultquill-capture-request";
const ROOT_NAME: &str = "faultquill-shortcut-v1";
const SOCKET_NAME: &str = "capture.sock";
type Result<T> = std::result::Result<T, String>;

pub struct Status {
    pub startup: Result<()>,
    // Set to false by the listener thread on unexpected exit.
    pub alive: Arc<AtomicBool>,
}

fn uid() -> u32 {
    // SAFETY: getuid takes no arguments and has no memory effects.
    unsafe { libc::getuid() }
}

fn private_directory(path: &Path) -> Result<()> {
    let m = fs::symlink_metadata(path).map_err(|_| "Shortcut runtime directory unavailable")?;
    if !path.is_absolute()
        || !m.is_dir()
        || m.file_type().is_symlink()
        || m.uid() != uid()
        || m.mode() & 0o077 != 0
    {
        return Err("Shortcut requires a private, user-owned runtime directory".into());
    }
    Ok(())
}

fn runtime_root(create: bool) -> Result<PathBuf> {
    let base =
        PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR is unset")?);
    private_directory(&base)?;
    let root = base.join(ROOT_NAME);
    if create {
        match fs::DirBuilder::new().mode(0o700).create(&root) {
            Ok(()) => {}
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(_) => return Err("Cannot create private shortcut directory".into()),
        }
    }
    private_directory(&root)?;
    Ok(root)
}

fn endpoint(root: &Path) -> Result<(UnixDatagram, File)> {
    private_directory(root)?;
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(root.join("listener.lock"))
        .map_err(|_| "Cannot open shortcut lock")?;
    let m = lock
        .metadata()
        .map_err(|_| "Cannot inspect shortcut lock")?;
    if !m.is_file() || m.uid() != uid() || m.mode() & 0o077 != 0 {
        return Err("Unsafe shortcut lock".into());
    }
    lock.try_lock()
        .map_err(|_| "Another FaultQuill shortcut listener is active")?;
    let path = root.join(SOCKET_NAME);
    match fs::symlink_metadata(&path) {
        Ok(m) if m.file_type().is_socket() && m.uid() == uid() => {
            // Only after acquiring the listener lock; a previous process may have crashed.
            fs::remove_file(&path).map_err(|_| "Cannot remove stale shortcut socket")?;
        }
        Ok(_) => return Err("Unexpected shortcut socket entry; not removed".into()),
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(_) => return Err("Cannot inspect shortcut socket".into()),
    }
    let socket = UnixDatagram::bind(&path).map_err(|_| "Cannot bind shortcut socket")?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
        .map_err(|_| "Cannot restrict shortcut socket")?;
    Ok((socket, lock))
}

fn send(root: &Path) -> Result<()> {
    private_directory(root)?;
    let path = root.join(SOCKET_NAME);
    let m = fs::symlink_metadata(&path).map_err(|_| "Open FaultQuill before using the shortcut")?;
    if !m.file_type().is_socket() || m.uid() != uid() || m.mode() & 0o077 != 0 {
        return Err("Unsafe shortcut socket".into());
    }
    let sender = UnixDatagram::unbound().map_err(|_| "Cannot create shortcut sender")?;
    sender
        .set_nonblocking(true)
        .map_err(|_| "Cannot configure shortcut sender")?;
    let count = sender
        .send_to(MESSAGE, path)
        .map_err(|_| "FaultQuill is not listening or is busy")?;
    if count != MESSAGE.len() {
        return Err("Shortcut request was not sent".into());
    }
    Ok(())
}

pub fn request() -> Result<()> {
    send(&runtime_root(false)?)
}

fn is_request(bytes: &[u8]) -> bool {
    bytes == MESSAGE
}

pub fn start(app: tauri::AppHandle) -> Status {
    let alive = Arc::new(AtomicBool::new(true));
    let startup = (|| -> Result<()> {
        let (socket, lock) = endpoint(&runtime_root(true)?)?;
        let alive_flag = Arc::clone(&alive);
        std::thread::Builder::new()
            .name("fq-shortcut".into())
            .spawn(move || {
                // Keep the advisory lock and blocking socket alive until process exit.
                let _lock = lock;
                let mut buf = [0_u8; 64];
                let mut last = None::<Instant>;
                loop {
                    match socket.recv(&mut buf) {
                        Ok(n) if is_request(&buf[..n]) => {
                            if last.is_some_and(|t| t.elapsed() < Duration::from_millis(250)) {
                                continue;
                            }
                            last = Some(Instant::now());
                            if app.emit_to("main", EVENT, ()).is_err() {
                                eprintln!("FaultQuill: shortcut event could not be delivered");
                            }
                        }
                        Ok(_) => {}
                        Err(e) if e.kind() == ErrorKind::Interrupted => {}
                        Err(_) => {
                            eprintln!("FaultQuill: shortcut listener stopped; restart to retry");
                            alive_flag.store(false, Ordering::Release);
                            break;
                        }
                    }
                }
            })
            .map_err(|_| "Cannot start shortcut listener")?;
        Ok(())
    })();
    Status { startup, alive }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!("fq-shortcut-{}", uuid::Uuid::new_v4()));
            fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
            Self(root)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn private_endpoint_accepts_fixed_message_and_excludes_second_listener() {
        let temp = Temp::new();
        let (socket, _lock) = endpoint(&temp.0).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(1)))
            .unwrap();
        assert!(endpoint(&temp.0).is_err());
        assert_eq!(
            fs::symlink_metadata(temp.0.join(SOCKET_NAME))
                .unwrap()
                .mode()
                & 0o777,
            0o600
        );
        send(&temp.0).unwrap();
        let mut buf = [0; 64];
        let n = socket.recv(&mut buf).unwrap();
        assert!(is_request(&buf[..n]));
        assert!(!is_request(b"capture-v1 extra"));
    }
    #[test]
    fn stale_socket_is_replaced_but_unexpected_file_is_preserved() {
        let temp = Temp::new();
        let (socket, lock) = endpoint(&temp.0).unwrap();
        drop(socket);
        drop(lock);
        let (socket, lock) = endpoint(&temp.0).unwrap();
        drop(socket);
        drop(lock);
        let path = temp.0.join(SOCKET_NAME);
        fs::remove_file(&path).unwrap();
        fs::write(&path, b"do not delete").unwrap();
        assert!(endpoint(&temp.0).is_err());
        assert_eq!(fs::read(path).unwrap(), b"do not delete");
    }
    #[test]
    fn rejects_shared_directory_and_absent_listener() {
        let temp = Temp::new();
        assert!(send(&temp.0).is_err());
        fs::set_permissions(&temp.0, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(endpoint(&temp.0).is_err());
    }
}
