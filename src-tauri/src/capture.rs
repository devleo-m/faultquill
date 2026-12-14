use std::{
    io::{ErrorKind, Read},
    os::fd::AsRawFd,
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

pub const MAX_PNG: usize = 32 * 1024 * 1024;
pub(crate) const MAX_PIXELS: u64 = 40_000_000;

pub struct Flameshot<'a> {
    pub cancel: &'a AtomicBool,
}

// Only the child started by FaultQuill is killed, never an unrelated daemon.
struct ChildGuard(Child);
impl Drop for ChildGuard {
    fn drop(&mut self) {
        if !matches!(self.0.try_wait(), Ok(Some(_))) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

fn capture_command(
    mut command: Command,
    cancel: &AtomicBool,
    timeout: Duration,
) -> Result<Option<Vec<u8>>, String> {
    if cancel.load(Ordering::Acquire) {
        return Ok(None);
    }
    let mut child = ChildGuard(
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Cannot launch capture provider. Check that Flameshot is installed.")?,
    );
    let mut stdout = child.0.stdout.take().ok_or("Missing capture pipe")?;
    let fd = stdout.as_raw_fd();
    // SAFETY: fd belongs to the live ChildStdout; fcntl only reads/sets its flags.
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    if flags < 0 || unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
        return Err("Cannot configure capture pipe".into());
    }
    let started = Instant::now();
    let mut bytes = Vec::new();
    let mut buffer = [0_u8; 64 * 1024];
    let mut eof = false;
    loop {
        if cancel.load(Ordering::Acquire) {
            return Ok(None);
        }
        if started.elapsed() >= timeout {
            return Err("Capture timed out; no evidence was added".into());
        }
        if !eof {
            match stdout.read(&mut buffer) {
                Ok(0) => eof = true,
                Ok(n) => {
                    if bytes.len() + n > MAX_PNG {
                        return Err("Capture exceeded 32 MiB".into());
                    }
                    bytes.extend_from_slice(&buffer[..n]);
                    continue;
                }
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => {}
                Err(_) => return Err("Capture output failed".into()),
            }
        }
        let status = child
            .0
            .try_wait()
            .map_err(|_| "Cannot wait for capture provider")?;
        if let (true, Some(status)) = (eof, status) {
            if cancel.load(Ordering::Acquire) {
                return Ok(None);
            }
            // Some Flameshot versions exit non-zero when the user presses Escape.
            // Treat empty output as a user cancel regardless of exit code.
            if bytes.is_empty() {
                return Ok(None);
            }
            if status.success() {
                return Ok(Some(bytes));
            }
            return Err("Captura falhou inesperadamente".into());
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

impl Flameshot<'_> {
    pub fn capture_raw(&self) -> Result<Option<Vec<u8>>, String> {
        // Give a clear message if Flameshot is not installed.
        if std::process::Command::new("which")
            .arg("flameshot")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| !s.success())
            .unwrap_or(true)
        {
            return Err(
                "Flameshot não está instalado. Execute: sudo apt install flameshot".into(),
            );
        }
        let mut command = Command::new("flameshot");
        command.args(["gui", "--raw"]);
        capture_command(command, self.cancel, Duration::from_secs(300))
    }
}

pub fn validate_png(bytes: &[u8]) -> Result<(u32, u32), String> {
    if bytes.len() > MAX_PNG
        || !bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || !bytes.ends_with(b"\x00\x00\x00\x00IEND\xae\x42\x60\x82")
    {
        return Err("Expected complete PNG evidence of at most 32 MiB".into());
    }
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_limits(png::Limits {
        bytes: 64 * 1024 * 1024,
    });
    let mut reader = decoder.read_info().map_err(|_| "Invalid PNG header")?;
    let (width, height) = (reader.info().width, reader.info().height);
    if width == 0
        || height == 0
        || u64::from(width) * u64::from(height) > MAX_PIXELS
        || reader.info().animation_control.is_some()
    {
        return Err("Unsupported PNG dimensions or animation".into());
    }
    let len = reader.output_buffer_size();
    if len > 160 * 1024 * 1024 {
        return Err("Decoded PNG exceeds memory limit".into());
    }
    let mut decoded = vec![0; len];
    reader
        .next_frame(&mut decoded)
        .map_err(|_| "Invalid PNG image data")?;
    reader.finish().map_err(|_| "Invalid PNG ending")?;
    Ok((width, height))
}

#[cfg(test)]
pub fn test_png() -> Vec<u8> {
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, 2, 1);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[0, 0, 0, 255, 255, 255]).unwrap();
        writer.finish().unwrap();
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_real_png() {
        assert_eq!(validate_png(&test_png()).unwrap(), (2, 1));
    }
    #[test]
    fn rejects_bad_and_truncated_png() {
        let bytes = test_png();
        assert!(validate_png(b"not png").is_err());
        assert!(validate_png(&bytes[..bytes.len() - 1]).is_err());
        let mut trailing = bytes;
        trailing.push(0);
        assert!(validate_png(&trailing).is_err());
    }
    #[test]
    fn hung_provider_times_out_and_is_reaped() {
        let mut command = Command::new("sleep");
        command.arg("30");
        let result = capture_command(command, &AtomicBool::new(false), Duration::from_millis(80));
        assert!(result.unwrap_err().contains("timed out"));
    }
    #[test]
    fn explicit_cancel_ends_running_provider() {
        let mut command = Command::new("sleep");
        command.arg("30");
        let cancel = AtomicBool::new(false);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(Duration::from_millis(100));
                cancel.store(true, Ordering::Release);
            });
            assert!(capture_command(command, &cancel, Duration::from_secs(3))
                .unwrap()
                .is_none());
        });
    }
    #[test]
    fn empty_output_is_always_cancel_regardless_of_exit_code() {
        let cancel = AtomicBool::new(false);
        // "true" exits 0, no output → cancel
        assert!(capture_command(Command::new("true"), &cancel, Duration::from_secs(3))
            .unwrap()
            .is_none());
        // "false" exits 1, no output → also cancel (Flameshot behaviour on Escape)
        assert!(capture_command(Command::new("false"), &cancel, Duration::from_secs(3))
            .unwrap()
            .is_none());
    }
}
