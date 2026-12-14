use crate::store::DraftItem;
use std::{
    fmt::Write as _,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};
use uuid::Uuid;
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

type Result<T> = std::result::Result<T, String>;

fn err(context: &str, e: impl std::fmt::Display) -> String {
    format!("{context}: {e}")
}

// Exact naming convention of Store::add_item in the existing schema.
// A manipulated report.json cannot cause arbitrary reads via ../ or symlinks.
fn evidence_name(index: usize, item: &DraftItem) -> Result<Option<&str>> {
    let Some(name) = item.image_file.as_deref() else {
        return Ok(None);
    };
    if name != format!("img-{:04}.png", index + 1) {
        return Err(format!("Nome de evidência inválido no item {}", index + 1));
    }
    Ok(Some(name))
}

fn read_png(path: &Path) -> Result<Vec<u8>> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .map_err(|e| err("Não foi possível abrir a evidência", e))?;
    let meta = file.metadata().map_err(|e| err("Evidência inválida", e))?;
    let limit = crate::capture::MAX_PNG as u64;
    if !meta.is_file() || meta.len() > limit {
        return Err("Evidência não é um PNG regular dentro do limite".into());
    }
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| err("Não foi possível ler a evidência", e))?;
    if bytes.len() as u64 > limit {
        return Err("Evidência excede o limite".into());
    }
    crate::capture::validate_png(&bytes)?;
    Ok(bytes)
}

fn markdown(items: &[DraftItem], date: &str) -> Result<(String, Vec<(String, String)>)> {
    let mut md = format!("# Relatório de desenvolvimento\n\nData (UTC): {date}\n\n");
    let mut images = Vec::new();
    if items.is_empty() {
        md.push_str("*Nenhum item registrado.*\n");
    }
    for (i, item) in items.iter().enumerate() {
        let n = i + 1;
        let title = item.title.replace(['\r', '\n'], " ");
        let title = if title.trim().is_empty() {
            format!("Item {n}")
        } else {
            title
        };
        // Writing into String is infallible.
        let _ = writeln!(md, "## {n}. {title}\n");
        if !item.text.is_empty() {
            let _ = writeln!(md, "{}\n", item.text);
        }
        if let Some(source) = evidence_name(i, item)? {
            let target = format!("imagens/{:03}.png", images.len() + 1);
            let _ = writeln!(md, "![Evidência](./{target})\n");
            images.push((source.to_owned(), target));
        }
    }
    Ok((md, images))
}

struct TempZip(PathBuf);
impl Drop for TempZip {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_file(&self.0) {
            if e.kind() != std::io::ErrorKind::NotFound {
                eprintln!("FaultQuill: não foi possível remover ZIP temporário: {e}");
            }
        }
    }
}

pub fn destination(path: &Path, private_root: &Path) -> Result<PathBuf> {
    let mut path = path.to_path_buf();
    match path.extension() {
        None => {
            path.set_extension("zip");
        }
        Some(ext) if ext.eq_ignore_ascii_case("zip") => {}
        _ => return Err("Escolha um arquivo com extensão .zip".into()),
    }
    let name = path
        .file_name()
        .ok_or("Nome de arquivo inválido")?
        .to_owned();
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or("Escolha um diretório de destino")?;
    let parent = parent
        .canonicalize()
        .map_err(|e| err("Destino inválido", e))?;
    let private_root = private_root
        .canonicalize()
        .map_err(|e| err("Diretório privado inválido", e))?;
    if parent.starts_with(&private_root) {
        return Err("Escolha um destino fora dos dados internos do FaultQuill".into());
    }
    let dest = parent.join(name);
    match fs::symlink_metadata(&dest) {
        Ok(_) => Err("O arquivo já existe. Escolha outro nome".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(dest),
        Err(e) => Err(err("Não foi possível verificar o destino", e)),
    }
}

/// Caller holds the Store mutex for the entire generation and retirement.
/// Destination must be normalized and outside the private data directory.
/// This function never changes or deletes a draft.
pub fn generate(items: &[DraftItem], draft_dir: &Path, dest: &Path, date: &str) -> Result<()> {
    let parent = dest.parent().ok_or("Destino inválido")?;
    let (md, images) = markdown(items, date)?;
    let temp_path = parent.join(format!(".faultquill-{}.zip.part", Uuid::new_v4()));
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp_path)
        .map_err(|e| err("Não foi possível criar o ZIP temporário", e))?;
    // Install guard only after successful create_new: never delete someone else's file.
    let temp = TempZip(temp_path);
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored)
        .unix_permissions(0o600);
    let mut writer = ZipWriter::new(file);
    writer
        .start_file("relatorio.md", options)
        .map_err(|e| err("ZIP", e))?;
    writer
        .write_all(md.as_bytes())
        .map_err(|e| err("Markdown", e))?;
    for (source, target) in &images {
        // Only one PNG at a time in memory. No image decoding/reencoding of output.
        let bytes = read_png(&draft_dir.join(source))?;
        writer
            .start_file(target.as_str(), options)
            .map_err(|e| err("ZIP", e))?;
        writer.write_all(&bytes).map_err(|e| err("PNG", e))?;
    }
    let file = writer
        .finish()
        .map_err(|e| err("Não foi possível finalizar ZIP", e))?;
    file.sync_all()
        .map_err(|e| err("Não foi possível sincronizar ZIP", e))?;
    drop(file);
    // Verify directory, names, sizes and CRC by reading every entry to EOF.
    let mut archive = ZipArchive::new(File::open(&temp.0).map_err(|e| err("Reabrir ZIP", e))?)
        .map_err(|e| err("ZIP inválido", e))?;
    if archive.len() != images.len() + 1 {
        return Err("ZIP contém uma quantidade incorreta de arquivos".into());
    }
    {
        let mut entry = archive
            .by_name("relatorio.md")
            .map_err(|e| err("Markdown ausente", e))?;
        let mut actual = Vec::new();
        entry
            .read_to_end(&mut actual)
            .map_err(|e| err("Verificar Markdown", e))?;
        if actual != md.as_bytes() {
            return Err("Markdown divergente no ZIP".into());
        }
    }
    for (source, target) in &images {
        let expected = read_png(&draft_dir.join(source))?;
        let mut entry = archive
            .by_name(target)
            .map_err(|e| err("Evidência ausente", e))?;
        if entry.size() != expected.len() as u64 {
            return Err("Tamanho de evidência divergente".into());
        }
        let mut actual = Vec::new();
        entry
            .read_to_end(&mut actual)
            .map_err(|e| err("Verificar evidência", e))?;
        if actual != expected {
            return Err("Evidência divergente no ZIP".into());
        }
    }
    drop(archive);
    // The final pathname becomes visible only after a complete verified archive.
    // hard_link refuses existing destinations atomically, including symlinks.
    fs::hard_link(&temp.0, dest).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            "O arquivo já existe. Escolha outro nome".to_owned()
        } else {
            err(
                "Não foi possível publicar o ZIP neste destino; use um diretório local",
                e,
            )
        }
    })?;
    drop(temp);
    File::open(parent)
        .and_then(|dir| dir.sync_all())
        .map_err(|e| {
            err(
                "ZIP criado, mas não foi possível confirmar sua durabilidade; relatório mantido",
                e,
            )
        })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    struct Tmp(PathBuf);
    impl Tmp {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!("fq-export-{}", Uuid::new_v4()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn item(title: &str, text: &str, image: Option<&str>) -> DraftItem {
        DraftItem {
            title: title.into(),
            text: text.into(),
            image_file: image.map(str::to_owned),
        }
    }
    fn entries(path: &Path) -> (Vec<String>, String) {
        let mut zip = ZipArchive::new(File::open(path).unwrap()).unwrap();
        let names = (0..zip.len())
            .map(|i| zip.by_index(i).unwrap().name().unwrap().to_string())
            .collect();
        let mut md = String::new();
        zip.by_name("relatorio.md")
            .unwrap()
            .read_to_string(&mut md)
            .unwrap();
        (names, md)
    }
    fn no_parts(dir: &Path) {
        assert!(fs::read_dir(dir).unwrap().all(|e| !e
            .unwrap()
            .file_name()
            .to_string_lossy()
            .ends_with(".zip.part")));
    }
    #[test]
    fn mixed_items_keep_order_and_image_bytes() {
        let tmp = Tmp::new();
        let png = crate::capture::test_png();
        fs::write(tmp.0.join("img-0001.png"), &png).unwrap();
        fs::write(tmp.0.join("img-0003.png"), &png).unwrap();
        let items = [
            item("Falha", "Descrição", Some("img-0001.png")),
            item("Texto", "linha 1\nlinha 2", None),
            item("", "", Some("img-0003.png")),
        ];
        let dest = tmp.0.join("meu-relatório.zip");
        generate(&items, &tmp.0, &dest, "2026-12-14").unwrap();
        let (names, md) = entries(&dest);
        assert_eq!(
            names,
            ["relatorio.md", "imagens/001.png", "imagens/002.png"]
        );
        assert!(md.find("## 1. Falha").unwrap() < md.find("## 2. Texto").unwrap());
        assert!(md.contains("## 3. Item 3"));
        assert!(md.contains("Descrição"));
        assert!(md.contains("linha 1\nlinha 2"));
        assert!(md.contains("![Evidência](./imagens/002.png)"));
        let mut zip = ZipArchive::new(File::open(&dest).unwrap()).unwrap();
        let mut actual = Vec::new();
        zip.by_name("imagens/002.png")
            .unwrap()
            .read_to_end(&mut actual)
            .unwrap();
        assert_eq!(actual, png);
        assert!(tmp.0.join("img-0001.png").exists());
        no_parts(&tmp.0);
    }
    #[test]
    fn empty_and_text_only() {
        let tmp = Tmp::new();
        for (i, items) in [vec![], vec![item("Nota", "texto", None)]]
            .iter()
            .enumerate()
        {
            let dest = tmp.0.join(format!("{i}.zip"));
            generate(items, &tmp.0, &dest, "2026-12-14").unwrap();
            let (names, md) = entries(&dest);
            assert_eq!(names, ["relatorio.md"]);
            assert!(md.contains(if i == 0 {
                "Nenhum item registrado"
            } else {
                "## 1. Nota"
            }));
        }
    }
    #[test]
    fn existing_destination_is_never_overwritten() {
        let tmp = Tmp::new();
        let dest = tmp.0.join("already.zip");
        fs::write(&dest, b"original").unwrap();
        assert!(generate(&[], &tmp.0, &dest, "2026-12-14").is_err());
        assert_eq!(fs::read(&dest).unwrap(), b"original");
        no_parts(&tmp.0);
    }
    #[test]
    fn invalid_missing_and_symlink_png_fail_without_partial_zip() {
        let tmp = Tmp::new();
        let dest = tmp.0.join("fail.zip");
        let items = [item("Bug", "", Some("img-0001.png"))];
        assert!(generate(&items, &tmp.0, &dest, "2026-12-14").is_err());
        let img = tmp.0.join("img-0001.png");
        fs::write(&img, b"invalid").unwrap();
        assert!(generate(&items, &tmp.0, &dest, "2026-12-14").is_err());
        fs::remove_file(&img).unwrap();
        fs::write(tmp.0.join("real.png"), crate::capture::test_png()).unwrap();
        symlink(tmp.0.join("real.png"), img).unwrap();
        assert!(generate(&items, &tmp.0, &dest, "2026-12-14").is_err());
        assert!(!dest.exists());
        no_parts(&tmp.0);
    }
    #[test]
    fn unsafe_source_name_is_rejected() {
        let tmp = Tmp::new();
        let dest = tmp.0.join("bad.zip");
        assert!(generate(
            &[item("x", "", Some("../secret.png"))],
            &tmp.0,
            &dest,
            "2026-12-14"
        )
        .is_err());
        assert!(!dest.exists());
        no_parts(&tmp.0);
    }
    #[test]
    fn destination_outside_private_root_with_zip_extension() {
        let tmp = Tmp::new();
        let private = tmp.0.join("private");
        fs::create_dir(&private).unwrap();
        assert_eq!(
            destination(&tmp.0.join("report"), &private).unwrap(),
            tmp.0.canonicalize().unwrap().join("report.zip")
        );
        assert!(destination(&private.join("report.zip"), &private).is_err());
        assert!(destination(&tmp.0.join("report.md"), &private).is_err());
        symlink(&private, tmp.0.join("alias")).unwrap();
        assert!(destination(&tmp.0.join("alias/report.zip"), &private).is_err());
    }
}
