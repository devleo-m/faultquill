use std::{
    env, fs,
    io::{self, Read, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
    process::{Command, ExitCode, ExitStatus, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_PNG: usize = 32 * 1024 * 1024;
const MAX_TEXT: usize = 16 * 1024;
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

// Bound stdout while allowing the interactive provider to wait for the user.
fn run_bounded(program: &str, args: &[&str], limit: usize) -> Result<(ExitStatus, Vec<u8>)> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()?;
    let mut bytes = Vec::new();
    let read_result = child
        .stdout
        .take()
        .expect("stdout is piped")
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes);
    if read_result.is_err() || bytes.len() > limit {
        let _ = child.kill();
        let _ = child.wait();
        read_result?;
        return Err(invalid("Provider output exceeded the configured limit").into());
    }
    Ok((child.wait()?, bytes))
}

fn be_u32(bytes: &[u8]) -> u32 {
    u32::from_be_bytes(bytes.try_into().expect("four bytes"))
}

// Structural smoke check only; not a full PNG decoder or CRC validator.
fn validate_png(bytes: &[u8]) -> Result<()> {
    if bytes.len() > MAX_PNG || !bytes.starts_with(PNG_SIGNATURE) {
        return Err(invalid("Expected bounded PNG data").into());
    }
    let mut offset = PNG_SIGNATURE.len();
    let mut header = false;
    let mut image_data = false;
    while bytes.len().saturating_sub(offset) >= 12 {
        let len = be_u32(&bytes[offset..offset + 4]) as usize;
        let end = offset
            .checked_add(12)
            .and_then(|n| n.checked_add(len))
            .filter(|&n| n <= bytes.len())
            .ok_or_else(|| invalid("Truncated PNG chunk"))?;
        let kind = &bytes[offset + 4..offset + 8];
        let data = &bytes[offset + 8..end - 4];
        if !header {
            if kind != b"IHDR" || len != 13 {
                return Err(invalid("Missing PNG header").into());
            }
            let width = be_u32(&data[..4]);
            let height = be_u32(&data[4..8]);
            if width == 0 || height == 0 || u64::from(width) * u64::from(height) > 40_000_000 {
                return Err(invalid("Unsupported PNG dimensions").into());
            }
            header = true;
        } else if kind == b"IHDR" {
            return Err(invalid("Duplicate PNG header").into());
        }
        if kind == b"IDAT" && !data.is_empty() {
            image_data = true;
        }
        if kind == b"IEND" {
            return if len == 0 && image_data && end == bytes.len() {
                Ok(())
            } else {
                Err(invalid("Invalid PNG ending").into())
            };
        }
        offset = end;
    }
    Err(invalid("Incomplete PNG").into())
}

fn report(description: &str) -> String {
    let mut text = String::from("# FaultQuill — QA finding (PoC)\n\n## Observed behavior\n\n");
    // Indented Markdown code block keeps user text literal, including HTML.
    for line in description.lines() {
        text.push_str("    ");
        text.push_str(line);
        text.push('\n');
    }
    text.push_str("\n## Evidence\n\n![Annotated screenshot](./evidence.png)\n");
    text
}

fn private_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

fn save_finding(root: &Path, png: &[u8], description: &str) -> Result<PathBuf> {
    validate_png(png)?;
    if description.trim().is_empty() || description.len() > MAX_TEXT {
        return Err(invalid("Description is empty or too long").into());
    }
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(root)?;
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let name = format!("finding-{stamp}-{}", std::process::id());
    let dir = root.join(name);
    fs::DirBuilder::new().mode(0o700).create(&dir)?;
    let write_result = (|| -> io::Result<()> {
        private_write(&dir.join("evidence.png"), png)?;
        private_write(&dir.join("REPORT.md"), report(description).as_bytes())?;
        Ok(())
    })();
    if let Err(error) = write_result {
        // Only clean up the unique directory created by this invocation.
        let _ = fs::remove_dir_all(&dir);
        return Err(error.into());
    }
    Ok(dir)
}

fn run() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let root = match args.next() {
        Some(path) => PathBuf::from(path),
        None => PathBuf::from(env::var_os("HOME").ok_or_else(|| invalid("HOME is unset"))?)
            .join(".local/share/faultquill/poc"),
    };
    if args.next().is_some() || !root.is_absolute() {
        return Err(invalid("Usage: faultquill-capture-poc [/absolute/output/directory]").into());
    }
    let (status, png) = run_bounded("flameshot", &["gui", "--raw"], MAX_PNG)?;
    if png.is_empty() {
        if status.success() {
            println!("No screenshot received (cancelled or provider returned no image).");
            return Ok(());
        }
        return Err(invalid("Capture cancelled or provider failed; no image saved").into());
    }
    if !status.success() {
        return Err(invalid("Capture provider failed; no image saved").into());
    }
    validate_png(&png)?;

    let (status, text) = run_bounded(
        "zenity",
        &[
            "--entry",
            "--title=FaultQuill — QA finding",
            "--text=Describe the issue:",
            "--width=540",
        ],
        MAX_TEXT,
    )?;
    if status.code() == Some(1) && text.is_empty() {
        println!("Description cancelled (or dialog closed); no finding saved.");
        return Ok(());
    }
    if !status.success() {
        return Err(invalid("Description dialog failed; no finding saved").into());
    }
    let description = String::from_utf8(text)?;
    if description.trim().is_empty() {
        println!("Empty description; no finding saved.");
        return Ok(());
    }
    let dir = save_finding(&root, &png, description.trim())?;
    println!("Saved: {}", dir.display());
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("FaultQuill PoC: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = &[
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d,
        0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01,
        0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53, 0xde, 0x00, 0x00, 0x00,
        0x0c, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x58, 0xde, 0xfd, 0x0b,
        0x00, 0x04, 0x09, 0x02, 0x2d, 0xc3, 0x0e, 0x73, 0x50, 0x00, 0x00, 0x00,
        0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ];

    #[test]
    fn accepts_png() {
        assert!(validate_png(PNG).is_ok());
    }

    #[test]
    fn rejects_empty_or_non_png() {
        assert!(validate_png(b"").is_err());
        assert!(validate_png(b"provider error").is_err());
    }

    #[test]
    fn rejects_truncated_and_trailing_data() {
        assert!(validate_png(&PNG[..PNG.len() - 1]).is_err());
        let mut trailing = PNG.to_vec();
        trailing.push(0);
        assert!(validate_png(&trailing).is_err());
    }

    #[test]
    fn rejects_invalid_dimensions() {
        let mut invalid = PNG.to_vec();
        invalid[16..20].fill(0);
        assert!(validate_png(&invalid).is_err());
    }

    #[test]
    fn report_preserves_literal_text_and_relative_image() {
        let text = report("Broken button\n<script>alert(1)</script>");
        assert!(text.contains("    Broken button\n    <script>alert(1)</script>\n"));
        assert!(text.contains("(./evidence.png)"));
    }

    #[test]
    fn saves_findings_without_overwriting() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = env::temp_dir().join(format!("faultquill-test-{stamp}-{}", std::process::id()));
        let first = save_finding(&root, PNG, "First finding").unwrap();
        let second = save_finding(&root, PNG, "Second finding").unwrap();
        assert_ne!(first, second);
        assert_eq!(fs::read(first.join("evidence.png")).unwrap(), PNG);
        assert!(fs::read_to_string(first.join("REPORT.md"))
            .unwrap()
            .contains("First finding"));
        assert!(save_finding(&root, PNG, "  ").is_err());
        assert_eq!(fs::read_dir(&root).unwrap().count(), 2);
        fs::remove_dir_all(root).unwrap();
    }
}
