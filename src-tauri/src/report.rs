use crate::store::DraftItem;
use std::{
    fmt::Write as _,
    fs::{self, OpenOptions},
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

type Result<T> = std::result::Result<T, String>;

fn fail(ctx: &str) -> impl FnOnce(std::io::Error) -> String + '_ {
    move |e| format!("{ctx}: {}", e.kind())
}

pub fn generate(
    items: &[DraftItem],
    draft_dir: &Path,
    dest_md: &Path,
) -> Result<()> {
    let parent = dest_md.parent().ok_or("Invalid destination path")?;

    let stem = dest_md
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("relatorio");

    let evidence_dir = parent.join(format!("{stem}_evidencias"));

    let mut md = String::new();
    let _ = writeln!(md, "# Relatório de desenvolvimento\n");

    let date = crate::store::now_unix()
        .map(|s| {
            let secs = s;
            let days = secs / 86400;
            let y = days_to_year(days);
            let rem = days - year_start(y);
            let (m, d) = days_to_md(rem, is_leap(y));
            format!("{y:04}-{m:02}-{d:02}")
        })
        .unwrap_or_else(|_| "data desconhecida".into());

    let _ = writeln!(md, "Data: {date}\n");

    if items.is_empty() {
        md.push_str("*Nenhum item registrado.*\n");
    }

    let mut evidence_to_copy: Vec<(std::path::PathBuf, String)> = Vec::new();

    for (i, item) in items.iter().enumerate() {
        let n = i + 1;
        let heading = if item.title.is_empty() {
            format!("## {n}. Item {n}")
        } else {
            format!("## {n}. {}", item.title)
        };
        let _ = writeln!(md, "{heading}\n");

        if !item.text.is_empty() {
            let _ = writeln!(md, "{}\n", item.text);
        }

        if let Some(img_file) = &item.image_file {
            let evidence_name = format!("{n:03}.png");
            let _ = writeln!(
                md,
                "![Evidência](./{stem}_evidencias/{evidence_name})\n"
            );
            evidence_to_copy.push((draft_dir.join(img_file), evidence_name));
        }
    }

    // Create evidence directory only if there are images.
    if !evidence_to_copy.is_empty() {
        fs::create_dir_all(&evidence_dir).map_err(fail("Cannot create evidence directory"))?;
        for (src, dst_name) in &evidence_to_copy {
            let dst = evidence_dir.join(dst_name);
            if dst.exists() {
                return Err(format!("Evidence file already exists: {dst_name}"));
            }
            fs::copy(src, &dst).map_err(fail("Cannot copy evidence image"))?;
        }
    }

    // Write Markdown atomically.
    let md_bytes = md.as_bytes();
    let temp_name = dest_md.with_extension("tmp");
    {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o644)
            .open(&temp_name)
            .map_err(fail("Cannot create report file"))?;
        f.write_all(md_bytes).map_err(fail("Cannot write report"))?;
        f.sync_all().map_err(fail("Cannot sync report"))?;
    }
    fs::rename(&temp_name, dest_md).map_err(|e| {
        let _ = fs::remove_file(&temp_name);
        fail("Cannot finalize report")(e)
    })?;

    Ok(())
}

// Minimal calendar math — no external deps.
fn is_leap(y: u64) -> bool {
    y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400))
}

fn year_start(y: u64) -> u64 {
    let y = y - 1970;
    365 * y + y / 4 - y / 100 + y / 400
}

fn days_to_year(days: u64) -> u64 {
    let mut y = 1970 + days / 366;
    while year_start(y + 1) <= days {
        y += 1;
    }
    y
}

fn days_to_md(rem: u64, leap: bool) -> (u8, u8) {
    let months: [u64; 12] = if leap {
        [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    } else {
        [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    };
    let mut rem = rem;
    for (i, &days) in months.iter().enumerate() {
        if rem < days {
            return ((i + 1) as u8, (rem + 1) as u8);
        }
        rem -= days;
    }
    (12, 31)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::DraftItem;
    use std::fs;
    use uuid::Uuid;

    struct Tmp(std::path::PathBuf);
    impl Tmp {
        fn new() -> Self {
            let p = std::env::temp_dir()
                .join(format!("fq-report-test-{}", Uuid::new_v4()));
            fs::create_dir_all(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
    }

    fn item(title: &str, text: &str) -> DraftItem {
        DraftItem { title: title.into(), text: text.into(), image_file: None }
    }

    #[test]
    fn empty_report_generates_valid_md() {
        let tmp = Tmp::new();
        let dest = tmp.0.join("relatorio.md");
        generate(&[], &tmp.0, &dest).unwrap();

        let md = fs::read_to_string(&dest).unwrap();
        assert!(md.contains("# Relatório de desenvolvimento"));
        assert!(md.contains("Data:"));
        assert!(md.contains("*Nenhum item registrado.*"));
        assert!(!tmp.0.join("relatorio_evidencias").exists());
    }

    #[test]
    fn text_only_items_appear_in_order() {
        let tmp = Tmp::new();
        let dest = tmp.0.join("relatorio.md");
        let items = vec![
            item("Botão não responde", "Ao clicar, nada acontece."),
            item("Alinhamento errado", "Campo fora do lugar."),
        ];
        generate(&items, &tmp.0, &dest).unwrap();

        let md = fs::read_to_string(&dest).unwrap();
        assert!(md.contains("## 1. Botão não responde"));
        assert!(md.contains("Ao clicar, nada acontece."));
        assert!(md.contains("## 2. Alinhamento errado"));
        assert!(md.contains("Campo fora do lugar."));
        assert!(!tmp.0.join("relatorio_evidencias").exists());
    }

    #[test]
    fn item_with_image_copies_file_and_links_correctly() {
        let tmp = Tmp::new();
        let png = crate::capture::test_png();
        let img_name = "img-0001.png";
        fs::write(tmp.0.join(img_name), &png).unwrap();

        let items = vec![DraftItem {
            title: "Erro visual".into(),
            text: "Veja a imagem.".into(),
            image_file: Some(img_name.into()),
        }];
        let dest = tmp.0.join("relatorio.md");
        generate(&items, &tmp.0, &dest).unwrap();

        let md = fs::read_to_string(&dest).unwrap();
        assert!(md.contains("![Evidência](./relatorio_evidencias/001.png)"));

        // Image was copied to evidencias folder
        let ev = tmp.0.join("relatorio_evidencias/001.png");
        assert!(ev.exists());
        assert_eq!(fs::read(&ev).unwrap(), png);
        // Original draft image still present
        assert!(tmp.0.join(img_name).exists());
    }

    #[test]
    fn multiple_images_numbered_sequentially() {
        let tmp = Tmp::new();
        let png = crate::capture::test_png();

        let mut items = Vec::new();
        for i in 1..=3u32 {
            let name = format!("img-{i:04}.png");
            fs::write(tmp.0.join(&name), &png).unwrap();
            items.push(DraftItem {
                title: format!("Item {i}"),
                text: String::new(),
                image_file: Some(name),
            });
        }

        let dest = tmp.0.join("relatorio.md");
        generate(&items, &tmp.0, &dest).unwrap();

        let md = fs::read_to_string(&dest).unwrap();
        assert!(md.contains("relatorio_evidencias/001.png"));
        assert!(md.contains("relatorio_evidencias/002.png"));
        assert!(md.contains("relatorio_evidencias/003.png"));

        for n in ["001", "002", "003"] {
            assert!(tmp.0.join(format!("relatorio_evidencias/{n}.png")).exists());
        }
    }

    #[test]
    fn title_empty_uses_fallback_heading() {
        let tmp = Tmp::new();
        let dest = tmp.0.join("relatorio.md");
        generate(&[item("", "sem título")], &tmp.0, &dest).unwrap();
        let md = fs::read_to_string(&dest).unwrap();
        assert!(md.contains("## 1. Item 1"));
    }

    #[test]
    fn stem_comes_from_destination_filename() {
        let tmp = Tmp::new();
        let png = crate::capture::test_png();
        let img_name = "img-0001.png";
        fs::write(tmp.0.join(img_name), &png).unwrap();

        // Use a custom filename — the evidencias folder must use that stem
        let dest = tmp.0.join("meu_relatorio_2026.md");
        let items = vec![DraftItem {
            title: "ok".into(),
            text: "teste".into(),
            image_file: Some(img_name.into()),
        }];
        generate(&items, &tmp.0, &dest).unwrap();
        let md = fs::read_to_string(&dest).unwrap();
        assert!(md.contains("meu_relatorio_2026_evidencias"));
        assert!(tmp.0.join("meu_relatorio_2026_evidencias/001.png").exists());
    }

    #[test]
    fn print_generated_markdown() {
        let tmp = Tmp::new();
        let png = crate::capture::test_png();
        fs::write(tmp.0.join("img-0001.png"), &png).unwrap();

        let items = vec![
            DraftItem {
                title: "Botão não responde".into(),
                text: "Ao clicar no botão Salvar, nenhuma ação acontece.".into(),
                image_file: Some("img-0001.png".into()),
            },
            item("Melhorar alinhamento", "O campo de pesquisa está desalinhado em 1920x1080."),
            item("", "Observação sem título."),
        ];
        let dest = tmp.0.join("relatorio_2026-12-13.md");
        generate(&items, &tmp.0, &dest).unwrap();
        let md = fs::read_to_string(&dest).unwrap();
        println!("\n========= MARKDOWN GERADO =========\n{md}\n===================================");
        assert!(md.contains("## 1. Botão não responde"));
        assert!(md.contains("## 2. Melhorar alinhamento"));
        assert!(md.contains("## 3. Item 3"));
    }

    #[test]
    fn calendar_dates_are_correct() {
        // 2026-12-13 00:00:00 UTC = 20800 days since epoch
        // year_start(2026) = 365*56 + 14 = 20454; rem = 346
        // days_to_md(346, false) => Dec 13 ✓
        // Unix = 20800 * 86400 = 1_797_120_000
        let stamp: u64 = 1_797_120_000;
        let days = stamp / 86400;
        let y = days_to_year(days);
        let rem = days - year_start(y);
        let (m, d) = days_to_md(rem, is_leap(y));
        assert_eq!((y, m, d), (2026, 12, 13));
    }
}
