//! ODF text document generator, independent of the widget and draft lifecycle.
use std::fmt::Write as _;
use std::io::{Cursor, Seek, Write};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};

pub type Result<T> = std::result::Result<T, String>;
const MIME: &str = "application/vnd.oasis.opendocument.text";
const MAX_PNG: usize = 32 * 1024 * 1024;
const MAX_PIXELS: u64 = 40_000_000;
const MAX_IMAGE_BYTES: u64 = 512 * 1024 * 1024;
const MAX_TEXT_BYTES: usize = 512 * 1024;
const MAX_ITEMS: usize = 9_999;

/// Borrowed text; the caller loads each image separately using the same index.
#[derive(Clone, Copy, Debug)]
pub struct Observation<'a> {
    pub title: &'a str,
    pub text: &'a str,
    pub has_image: bool,
}

const NS: &str = r#"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:meta="urn:oasis:names:tc:opendocument:xmlns:meta:1.0" office:version="1.3""#;
const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>"#;

fn styles() -> String {
    format!(
        r##"{XML}<office:document-styles {NS}>
<office:styles>
<style:default-style style:family="paragraph"><style:paragraph-properties fo:margin-top="0cm" fo:margin-bottom="0.22cm" fo:line-height="125%"/><style:text-properties fo:font-family="Liberation Sans" fo:font-size="11pt" fo:color="#252330"/></style:default-style>
<style:style style:name="FQTitle" style:family="paragraph" style:master-page-name="FQMaster"><style:paragraph-properties fo:margin-top="0.1cm" fo:margin-bottom="0.3cm" fo:keep-with-next="always"/><style:text-properties fo:font-size="23pt" fo:font-weight="bold" fo:color="#32234F"/></style:style>
<style:style style:name="FQDate" style:family="paragraph"><style:paragraph-properties fo:margin-bottom="0.65cm"/><style:text-properties fo:font-size="10pt" fo:color="#655D71"/></style:style>
<style:style style:name="FQHeading" style:family="paragraph"><style:paragraph-properties fo:margin-top="0.48cm" fo:margin-bottom="0.2cm" fo:keep-with-next="always"/><style:text-properties fo:font-size="15pt" fo:font-weight="bold" fo:color="#49317A"/></style:style>
<style:style style:name="FQBody" style:family="paragraph"><style:paragraph-properties fo:orphans="2" fo:widows="2"/></style:style>
<style:style style:name="FQImage" style:family="paragraph"><style:paragraph-properties fo:text-align="center" fo:margin-top="0.2cm" fo:margin-bottom="0.08cm" fo:keep-with-next="always"/></style:style>
<style:style style:name="FQCaption" style:family="paragraph"><style:paragraph-properties fo:text-align="center" fo:margin-bottom="0.4cm"/><style:text-properties fo:font-size="9pt" fo:color="#655D71"/></style:style>
<style:style style:name="FQHeader" style:family="paragraph"><style:paragraph-properties fo:border-bottom="0.025cm solid #A78BFA" fo:padding-bottom="0.12cm" fo:margin-bottom="0.1cm"/><style:text-properties fo:font-size="10pt" fo:font-weight="bold" fo:color="#49317A"/></style:style>
<style:style style:name="FQFooter" style:family="paragraph"><style:paragraph-properties fo:text-align="end" fo:border-top="0.018cm solid #D8D2E0" fo:padding-top="0.12cm"/><style:text-properties fo:font-size="9pt" fo:color="#655D71"/></style:style>
<style:style style:name="FQGraphic" style:family="graphic"><style:graphic-properties style:vertical-pos="top" style:vertical-rel="baseline" fo:padding="0cm" fo:border="none"/></style:style>
</office:styles>
<office:automatic-styles><style:page-layout style:name="FQA4"><style:page-layout-properties fo:page-width="21cm" fo:page-height="29.7cm" style:print-orientation="portrait" fo:margin-top="1.8cm" fo:margin-bottom="1.8cm" fo:margin-left="2cm" fo:margin-right="2cm"/><style:header-style><style:header-footer-properties fo:min-height="0.55cm" fo:margin-bottom="0.4cm"/></style:header-style><style:footer-style><style:header-footer-properties fo:min-height="0.55cm" fo:margin-top="0.4cm"/></style:footer-style></style:page-layout></office:automatic-styles>
<office:master-styles><style:master-page style:name="FQMaster" style:page-layout-name="FQA4"><style:header><text:p text:style-name="FQHeader">FAULTQUILL — QA</text:p></style:header><style:footer><text:p text:style-name="FQFooter">FaultQuill · Página <text:page-number text:select-page="current">1</text:page-number></text:p></style:footer></style:master-page></office:master-styles>
</office:document-styles>"##
    )
}

fn meta() -> String {
    format!(
        r#"{XML}<office:document-meta {NS}><office:meta><meta:generator>FaultQuill</meta:generator></office:meta></office:document-meta>"#
    )
}

// Preserve text exactly where XML/ODF permit it, without interpreting markup.
fn odf_text(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    for ch in value.replace("\r\n", "\n").replace('\r', "\n").chars() {
        match ch {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '"' => output.push_str("&quot;"),
            '\'' => output.push_str("&apos;"),
            ' ' => output.push_str("<text:s/>"),
            '\t' => output.push_str("<text:tab/>"),
            '\n' => output.push_str("<text:line-break/>"),
            '\u{0}'..='\u{1f}' | '\u{fffe}' | '\u{ffff}' => output.push('\u{fffd}'),
            _ => output.push(ch),
        }
    }
    output
}

fn check_date(date: &str) -> Result<()> {
    let b = date.as_bytes();
    if b.len() != 10
        || b[4] != b'-'
        || b[7] != b'-'
        || b.iter()
            .enumerate()
            .any(|(i, c)| i != 4 && i != 7 && !c.is_ascii_digit())
    {
        return Err("Data UTC inválida".into());
    }
    let year = date[..4].parse::<u32>().map_err(|_| "Ano inválido")?;
    let month = date[5..7].parse::<u32>().map_err(|_| "Mês inválido")?;
    let day = date[8..].parse::<u32>().map_err(|_| "Dia inválido")?;
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let max = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    if year == 0 || day == 0 || day > max {
        return Err("Data UTC inválida".into());
    }
    Ok(())
}

// Same PNG bounds as the existing capture engine; no external links or APNG.
fn png_dimensions(bytes: &[u8]) -> Result<(u32, u32)> {
    if bytes.len() > MAX_PNG
        || !bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || !bytes.ends_with(b"\x00\x00\x00\x00IEND\xae\x42\x60\x82")
    {
        return Err("PNG inválido ou maior que 32 MiB".into());
    }
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_limits(png::Limits {
        bytes: 64 * 1024 * 1024,
    });
    let mut reader = decoder.read_info().map_err(|_| "Cabeçalho PNG inválido")?;
    let (w, h) = (reader.info().width, reader.info().height);
    let pixels = u64::from(w) * u64::from(h);
    if pixels == 0
        || pixels > MAX_PIXELS
        || reader.info().animation_control.is_some()
        || reader.output_buffer_size() > 160 * 1024 * 1024
    {
        return Err("PNG fora dos limites permitidos".into());
    }
    let mut decoded = vec![0; reader.output_buffer_size()];
    reader
        .next_frame(&mut decoded)
        .map_err(|_| "PNG inválido")?;
    reader.finish().map_err(|_| "Final PNG inválido")?;
    Ok((w, h))
}

fn image_cm(w: u32, h: u32) -> (f64, f64) {
    let (w, h) = (f64::from(w), f64::from(h));
    // A4 with 17 cm usable width. Keep original proportions and do not
    // upscale tiny screenshots beyond their nominal 96-dpi size.
    let scale = (16.8 / w).min(17.0 / h).min(2.54 / 96.0);
    (w * scale, h * scale)
}

fn entry<W: Write + Seek>(zip: &mut ZipWriter<W>, name: &str, data: &[u8]) -> Result<()> {
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored)
        .unix_permissions(0o600);
    zip.start_file(name, options)
        .map_err(|e| format!("ODT: {e}"))?;
    zip.write_all(data).map_err(|e| format!("ODT: {e}"))
}

/// Write one ODT to a fresh seekable staging stream. No disk paths are accepted
/// from observations. `load_image` is called once per image, by zero-based index.
/// On error discard the staging stream; never retire a draft here.
/// The caller owns atomic publication, durability and destination validation.
pub fn write_odt<W: Write + Seek>(
    out: W,
    date: &str,
    items: &[Observation<'_>],
    mut load_image: impl FnMut(usize) -> Result<Vec<u8>>,
) -> Result<W> {
    check_date(date)?;
    if items.len() > MAX_ITEMS {
        return Err("Quantidade de observações excede o limite".into());
    }
    let text_bytes = items.iter().try_fold(0usize, |n, item| {
        n.checked_add(item.title.len())?
            .checked_add(item.text.len())
    });
    if !text_bytes.is_some_and(|n| n <= MAX_TEXT_BYTES) {
        return Err("Texto do relatório excede o limite de 512 KiB".into());
    }
    let mut zip = ZipWriter::new(out);
    // ODF package rule: mimetype must be first, stored, with no extra field.
    entry(&mut zip, "mimetype", MIME.as_bytes())?;
    let mut body = format!(
        r#"{XML}<office:document-content {NS}><office:body><office:text><text:p text:style-name="FQTitle">Relatório de desenvolvimento</text:p><text:p text:style-name="FQDate">Data (UTC): {date}</text:p>"#
    );
    let mut manifest = format!(
        r#"{XML}<manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0" manifest:version="1.3"><manifest:file-entry manifest:full-path="/" manifest:version="1.3" manifest:media-type="{MIME}"/><manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml"/><manifest:file-entry manifest:full-path="styles.xml" manifest:media-type="text/xml"/><manifest:file-entry manifest:full-path="meta.xml" manifest:media-type="text/xml"/>"#
    );
    let mut total = 0u64;
    let mut image_count = 0usize;
    if items.is_empty() {
        body.push_str(r#"<text:p text:style-name="FQBody">Nenhum item registrado.</text:p>"#);
    }
    for (i, item) in items.iter().enumerate() {
        let n = i + 1;
        let title = item.title.replace(['\r', '\n'], " ");
        let title = if title.trim().is_empty() {
            format!("Item {n}")
        } else {
            title
        };
        let _ = write!(
            body,
            r#"<text:h text:style-name="FQHeading" text:outline-level="1">{n}.<text:s/>{}</text:h>"#,
            odf_text(&title)
        );
        if !item.text.is_empty() {
            let _ = write!(
                body,
                r#"<text:p text:style-name="FQBody">{}</text:p>"#,
                odf_text(item.text)
            );
        }
        if item.has_image {
            let bytes = load_image(i)?;
            total = total
                .checked_add(bytes.len() as u64)
                .ok_or("Tamanho inválido")?;
            if total > MAX_IMAGE_BYTES {
                return Err("Evidências do ODT excedem 512 MiB; rascunho preservado".into());
            }
            let (w, h) = png_dimensions(&bytes)?;
            let (w, h) = image_cm(w, h);
            image_count += 1;
            let path = format!("Pictures/{image_count:04}.png");
            entry(&mut zip, &path, &bytes)?;
            let _ = write!(
                manifest,
                r#"<manifest:file-entry manifest:full-path="{path}" manifest:media-type="image/png"/>"#
            );
            let _ = write!(
                body,
                r#"<text:p text:style-name="FQImage"><draw:frame draw:style-name="FQGraphic" draw:name="Evidencia{n}" text:anchor-type="as-char" svg:width="{w:.4}cm" svg:height="{h:.4}cm"><draw:image xlink:href="{path}" xlink:type="simple" xlink:show="embed" xlink:actuate="onLoad"/></draw:frame></text:p><text:p text:style-name="FQCaption">Evidência {n}</text:p>"#
            );
        }
    }
    body.push_str("</office:text></office:body></office:document-content>");
    manifest.push_str("</manifest:manifest>");
    entry(&mut zip, "content.xml", body.as_bytes())?;
    entry(&mut zip, "styles.xml", styles().as_bytes())?;
    entry(&mut zip, "meta.xml", meta().as_bytes())?;
    entry(&mut zip, "META-INF/manifest.xml", manifest.as_bytes())?;
    zip.finish().map_err(|e| format!("Finalizar ODT: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use zip::ZipArchive;

    fn png() -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut bytes, 2, 1);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer
                .write_image_data(&[255, 0, 0, 255, 255, 255, 255, 255])
                .unwrap();
            writer.finish().unwrap();
        }
        bytes
    }
    fn build(items: &[Observation<'_>]) -> Vec<u8> {
        write_odt(Cursor::new(Vec::new()), "2026-12-14", items, |_| Ok(png()))
            .unwrap()
            .into_inner()
    }
    fn read(z: &mut ZipArchive<Cursor<Vec<u8>>>, name: &str) -> Vec<u8> {
        let mut buf = Vec::new();
        z.by_name(name).unwrap().read_to_end(&mut buf).unwrap();
        buf
    }
    #[test]
    fn mime_first_stored_no_extra_field() {
        let raw = build(&[]);
        assert_eq!(&raw[..4], b"PK\x03\x04");
        assert_eq!(&raw[8..10], &[0, 0]);
        assert_eq!(&raw[26..30], &[8, 0, 0, 0]);
        assert_eq!(&raw[30..38], b"mimetype");
        assert_eq!(&raw[38..38 + MIME.len()], MIME.as_bytes());
        let mut z = ZipArchive::new(Cursor::new(raw)).unwrap();
        assert_eq!(z.len(), 5);
        assert!(String::from_utf8(read(&mut z, "content.xml"))
            .unwrap()
            .contains("Nenhum item registrado."));
    }
    #[test]
    fn mixed_items_embedded_images_and_escaped_text() {
        let items = [
            Observation {
                title: "Falha <x>",
                text: "A & B\n  ação\tç",
                has_image: true,
            },
            Observation {
                title: "",
                text: "texto",
                has_image: false,
            },
            Observation {
                title: "",
                text: "",
                has_image: true,
            },
        ];
        let mut called = Vec::new();
        let raw = write_odt(Cursor::new(Vec::new()), "2026-12-14", &items, |i| {
            called.push(i);
            Ok(png())
        })
        .unwrap()
        .into_inner();
        assert_eq!(called, [0, 2]);
        let mut z = ZipArchive::new(Cursor::new(raw)).unwrap();
        assert_eq!(z.len(), 7);
        let content = String::from_utf8(read(&mut z, "content.xml")).unwrap();
        assert!(content.contains("Falha<text:s/>&lt;x&gt;"));
        assert!(content.contains(
            "A<text:s/>&amp;<text:s/>B<text:line-break/><text:s/><text:s/>ação<text:tab/>ç"
        ));
        assert!(content.contains("2.<text:s/>Item<text:s/>2"));
        assert!(content.contains("3.<text:s/>Item<text:s/>3"));
        assert!(content.contains("Pictures/0002.png"));
        assert_eq!(read(&mut z, "Pictures/0001.png"), png());
        assert_eq!(read(&mut z, "Pictures/0002.png"), png());
        let manifest = String::from_utf8(read(&mut z, "META-INF/manifest.xml")).unwrap();
        assert!(manifest.contains(
            "manifest:full-path=\"Pictures/0002.png\" manifest:media-type=\"image/png\""
        ));
        assert!(String::from_utf8(read(&mut z, "styles.xml"))
            .unwrap()
            .contains("text:page-number"));
    }
    #[test]
    fn text_only_never_loads_image() {
        let item = Observation {
            title: "Nota",
            text: "Texto",
            has_image: false,
        };
        let out = write_odt(Cursor::new(Vec::new()), "2026-12-14", &[item], |_| {
            panic!("unexpected image")
        })
        .unwrap();
        assert_eq!(ZipArchive::new(out).unwrap().len(), 5);
    }
    #[test]
    fn invalid_images_and_loader_errors_are_rejected() {
        let items = [Observation {
            title: "Bug",
            text: "",
            has_image: true,
        }];
        assert!(
            write_odt(Cursor::new(Vec::new()), "2026-12-14", &items, |_| Ok(
                b"not png".to_vec()
            ))
            .is_err()
        );
        assert!(
            write_odt(Cursor::new(Vec::new()), "2026-12-14", &items, |_| Err(
                "missing".into()
            ))
            .is_err()
        );
        let mut corrupt = png();
        corrupt.truncate(corrupt.len() - 4);
        assert!(png_dimensions(&corrupt).is_err());
    }
    #[test]
    fn dimensions_preserve_ratio_and_fit_page() {
        for (w, h) in [(1920, 1080), (1080, 1920), (3840, 2160), (2, 1)] {
            let (a, b) = image_cm(w, h);
            assert!(a <= 16.8 && b <= 17.0 && a > 0.0 && b > 0.0);
            assert!((a / b - f64::from(w) / f64::from(h)).abs() < 1e-8);
        }
    }
    #[test]
    fn date_and_control_char_validation() {
        assert!(check_date("2024-02-29").is_ok());
        for invalid in [
            "2026-02-29",
            "2026-13-01",
            "2026-12-00",
            "<script>!!",
            "2026-1-01",
        ] {
            assert!(check_date(invalid).is_err());
        }
        assert_eq!(odf_text("\u{0}\r\n\u{ffff}"), "�<text:line-break/>�");
    }
}
