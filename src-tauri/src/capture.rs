use std::{
    io::Read,
    process::{Command, Stdio},
};

pub const MAX_PNG: usize = 32 * 1024 * 1024;
const MAX_PIXELS: u64 = 40_000_000;

pub trait CaptureProvider {
    fn capture(&self) -> Result<Option<Vec<u8>>, String>;
}

pub struct Flameshot;

impl CaptureProvider for Flameshot {
    fn capture(&self) -> Result<Option<Vec<u8>>, String> {
        let mut child = Command::new("flameshot")
            .args(["gui", "--raw"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Cannot launch Flameshot. Check that it is installed.")?;
        let mut bytes = Vec::new();
        let result = child
            .stdout
            .take()
            .expect("piped stdout")
            .take(MAX_PNG as u64 + 1)
            .read_to_end(&mut bytes);
        if result.is_err() || bytes.len() > MAX_PNG {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Capture output failed or exceeded 32 MiB".into());
        }
        let status = child
            .wait()
            .map_err(|_| "Cannot wait for capture provider")?;
        if bytes.is_empty() && status.success() {
            return Ok(None);
        }
        if !status.success() {
            return Err("Capture cancelled or failed; no evidence was added".into());
        }
        // The persistence boundary validates decoded PNG data before writing.
        Ok(Some(bytes))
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
}
