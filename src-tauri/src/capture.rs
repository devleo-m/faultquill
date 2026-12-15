use serde::{Deserialize, Serialize};
use xcap::Monitor;

pub const MAX_PNG: usize = 32 * 1024 * 1024;
const MAX_PIXELS: u64 = 40_000_000;
const MAX_MARKS: usize = 64;
const STROKE: u32 = 3;

type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug)]
pub struct Frame {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

#[derive(Clone, Serialize)]
pub struct Preview {
    pub width: u32,
    pub height: u32,
    pub image_base64: String,
}

fn pixel_bytes(width: u32, height: u32) -> Result<usize> {
    let pixels = u64::from(width) * u64::from(height);
    if pixels == 0 || pixels > MAX_PIXELS {
        return Err("Dimensões de captura fora do limite".into());
    }
    Ok((pixels * 4) as usize)
}

fn checked(rect: Rect, width: u32, height: u32) -> Result<Rect> {
    if rect.width == 0
        || rect.height == 0
        || rect.x.checked_add(rect.width).is_none_or(|end| end > width)
        || rect
            .y
            .checked_add(rect.height)
            .is_none_or(|end| end > height)
    {
        return Err("Retângulo fora dos limites da imagem".into());
    }
    Ok(rect)
}

impl Frame {
    fn new(width: u32, height: u32, rgba: Vec<u8>) -> Result<Self> {
        if rgba.len() != pixel_bytes(width, height)? {
            return Err("Dados da captura inválidos".into());
        }
        Ok(Self {
            width,
            height,
            rgba,
        })
    }

    pub fn capture_primary() -> Result<Self> {
        let monitors =
            Monitor::all().map_err(|e| format!("Não foi possível listar monitores: {e}"))?;
        if monitors.is_empty() {
            return Err("Nenhum monitor disponível para captura".into());
        }
        // MVP: only the primary monitor. Never silently capture a different screen
        // on a multi-monitor setup if its primary monitor cannot be determined.
        let mut primary = None;
        for monitor in &monitors {
            if monitor.is_primary().unwrap_or(false) {
                primary = Some(monitor);
                break;
            }
        }
        let monitor = primary
            .or_else(|| (monitors.len() == 1).then(|| &monitors[0]))
            .ok_or("Não foi possível identificar o monitor principal")?;
        pixel_bytes(
            monitor.width().map_err(|e| e.to_string())?,
            monitor.height().map_err(|e| e.to_string())?,
        )?;
        let image = monitor.capture_image().map_err(|e| {
            format!("Captura nativa falhou. Verifique as permissões do ambiente gráfico (X11/Wayland): {e}")
        })?;
        let (width, height) = image.dimensions();
        Self::new(width, height, image.into_raw())
    }

    pub fn preview(&self) -> Result<Preview> {
        use base64::{engine::general_purpose::STANDARD, Engine as _};
        let png = encode(self.width, self.height, &self.rgba)?;
        Ok(Preview {
            width: self.width,
            height: self.height,
            image_base64: STANDARD.encode(png),
        })
    }

    pub fn finish(&self, crop: Rect, marks: &[Rect]) -> Result<Vec<u8>> {
        let crop = checked(crop, self.width, self.height)?;
        if marks.len() > MAX_MARKS {
            return Err("Máximo de 64 marcações por captura".into());
        }
        for &mark in marks {
            checked(mark, crop.width, crop.height)?;
        }
        let mut out = Vec::with_capacity(pixel_bytes(crop.width, crop.height)?);
        for y in crop.y..crop.y + crop.height {
            let start = (y as usize * self.width as usize + crop.x as usize) * 4;
            let end = start + crop.width as usize * 4;
            out.extend_from_slice(&self.rgba[start..end]);
        }
        // Draw an opaque red, inward-only border; no change to the interior.
        for mark in marks {
            let w = mark.width;
            let h = mark.height;
            for y in 0..h {
                let row = ((mark.y + y) as usize * crop.width as usize + mark.x as usize) * 4;
                let mut paint = |start: u32, end: u32| {
                    for pixel in out[row + start as usize * 4..row + end as usize * 4]
                        .as_chunks_mut::<4>()
                        .0
                    {
                        *pixel = [255, 0, 0, 255];
                    }
                };
                if y < STROKE || h - y <= STROKE || w <= STROKE * 2 {
                    paint(0, w);
                } else {
                    paint(0, STROKE);
                    paint(w - STROKE, w);
                }
            }
        }
        encode(crop.width, crop.height, &out)
    }
}

fn encode(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>> {
    if rgba.len() != pixel_bytes(width, height)? {
        return Err("Buffer de imagem inválido".into());
    }
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(rgba).map_err(|e| e.to_string())?;
        writer.finish().map_err(|e| e.to_string())?;
    }
    if bytes.len() > MAX_PNG {
        return Err("PNG excede 32 MiB; reduza a resolução ou o tamanho da região".into());
    }
    Ok(bytes)
}

// Existing store expects a complete, bounded PNG. Retain its validation contract.
pub fn validate_png(bytes: &[u8]) -> Result<(u32, u32)> {
    if bytes.len() > MAX_PNG
        || !bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || !bytes.ends_with(b"\x00\x00\x00\x00IEND\xae\x42\x60\x82")
    {
        return Err("PNG inválido ou maior que 32 MiB".into());
    }
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_limits(png::Limits {
        bytes: 64 * 1024 * 1024,
    });
    let mut reader = decoder.read_info().map_err(|_| "Cabeçalho PNG inválido")?;
    let (width, height) = (reader.info().width, reader.info().height);
    pixel_bytes(width, height)?;
    if reader.info().animation_control.is_some() || reader.output_buffer_size() > 160 * 1024 * 1024
    {
        return Err("PNG fora dos limites permitidos".into());
    }
    let mut decoded = vec![0; reader.output_buffer_size()];
    reader
        .next_frame(&mut decoded)
        .map_err(|_| "Imagem PNG inválida")?;
    reader.finish().map_err(|_| "Final PNG inválido")?;
    Ok((width, height))
}

#[cfg(test)]
pub fn test_png() -> Vec<u8> {
    encode(2, 1, &[0, 0, 0, 255, 255, 255, 255, 255]).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: u32, y: u32, width: u32, height: u32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    fn fixture() -> Frame {
        let rgba = (0..20)
            .flat_map(|y| (0..20).flat_map(move |x| [x, y, 100, 255]))
            .collect();
        Frame::new(20, 20, rgba).unwrap()
    }

    fn pixels(bytes: &[u8]) -> Vec<u8> {
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .unwrap();
        let mut out = vec![0; reader.output_buffer_size()];
        reader.next_frame(&mut out).unwrap();
        out
    }

    #[test]
    fn crop_preserves_original_pixels_and_dimensions() {
        let f = fixture();
        let bytes = f.finish(rect(4, 5, 10, 10), &[]).unwrap();
        assert_eq!(validate_png(&bytes).unwrap(), (10, 10));
        let rgba = pixels(&bytes);
        assert_eq!(&rgba[..4], &[4, 5, 100, 255]);
        assert_eq!(&rgba[396..400], &[13, 14, 100, 255]);
    }

    #[test]
    fn red_border_is_baked_in_but_center_unchanged() {
        let f = fixture();
        let bytes = f.finish(rect(4, 5, 12, 12), &[rect(1, 1, 10, 10)]).unwrap();
        let rgba = pixels(&bytes);
        let pixel = |x: usize, y: usize| &rgba[(y * 12 + x) * 4..(y * 12 + x + 1) * 4];
        assert_eq!(pixel(1, 1), &[255, 0, 0, 255]);
        assert_eq!(pixel(10, 10), &[255, 0, 0, 255]);
        assert_eq!(pixel(5, 5), &[9, 10, 100, 255]);
        assert_eq!(pixel(0, 0), &[4, 5, 100, 255]);
        assert_eq!(f.rgba[0..4], [0, 0, 100, 255]);
    }

    #[test]
    fn invalid_geometry_and_excess_marks_are_rejected() {
        let f = fixture();
        for crop in [
            rect(0, 0, 0, 1),
            rect(19, 19, 2, 2),
            rect(u32::MAX, 0, 1, 1),
        ] {
            assert!(f.finish(crop, &[]).is_err());
        }
        assert!(f.finish(rect(1, 1, 10, 10), &[rect(9, 9, 2, 2)]).is_err());
        assert!(f
            .finish(rect(1, 1, 10, 10), &[rect(0, 0, 1, 1); 65])
            .is_err());
    }

    #[test]
    fn frame_and_png_limits_are_enforced() {
        assert!(Frame::new(0, 1, vec![]).is_err());
        assert!(Frame::new(u32::MAX, u32::MAX, vec![]).is_err());
        assert!(Frame::new(2, 2, vec![0; 15]).is_err());
        let mut bytes = test_png();
        assert_eq!(validate_png(&bytes).unwrap(), (2, 1));
        bytes.push(0);
        assert!(validate_png(&bytes).is_err());
    }
}
