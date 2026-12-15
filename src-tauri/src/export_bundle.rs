//! All-or-nothing publication of the three report formats on Linux.
use crate::{capture, report, store::DraftItem};
use faultquill::odt::{write_odt, Observation};
use std::{
    ffi::CString,
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom},
    os::unix::{
        ffi::OsStrExt,
        fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
use uuid::Uuid;
use zip::ZipArchive;

type Result<T> = std::result::Result<T, String>;
const ZIP: &str = "Relatorio.zip";
const ODT: &str = "Relatorio.odt";
const PDF: &str = "Relatorio.pdf";
const MIME: &[u8] = b"application/vnd.oasis.opendocument.text";
const MAX_EVIDENCE: u64 = 512 * 1024 * 1024;
const MAX_PDF: u64 = 768 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(120);

fn err(context: &str, error: impl std::fmt::Display) -> String {
    format!("{context}: {error}")
}

fn regular(path: &Path) -> Result<File> {
    let f = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .map_err(|e| err("Abrir arquivo", e))?;
    if !f.metadata().map_err(|e| err("Metadados", e))?.is_file() {
        return Err("Arquivo não regular".into());
    }
    Ok(f)
}

fn preflight(items: &[DraftItem], draft: &Path) -> Result<()> {
    let mut total = 0u64;
    for (index, item) in items.iter().enumerate() {
        if let Some(name) = &item.image_file {
            if name != &format!("img-{:04}.png", index + 1) {
                return Err("Nome de evidência inválido".into());
            }
            let size = regular(&draft.join(name))?
                .metadata()
                .map_err(|e| err("Metadados da evidência", e))?
                .len();
            if size > capture::MAX_PNG as u64 {
                return Err("Evidência excede 32 MiB".into());
            }
            total = total.checked_add(size).ok_or("Tamanho inválido")?;
            if total > MAX_EVIDENCE {
                return Err("Relatório excede 512 MiB de evidências; rascunho preservado".into());
            }
        }
    }
    Ok(())
}

struct Stage(Option<PathBuf>);
impl Drop for Stage {
    fn drop(&mut self) {
        if let Some(path) = &self.0 {
            if let Err(e) = fs::remove_dir_all(path) {
                eprintln!("FaultQuill: limpar exportação temporária: {e}");
            }
        }
    }
}

fn new_stage(parent: &Path) -> Result<Stage> {
    let path = parent.join(format!(".faultquill-{}.part", Uuid::new_v4()));
    fs::DirBuilder::new()
        .mode(0o700)
        .create(&path)
        .map_err(|e| err("Criar pasta temporária", e))?;
    Ok(Stage(Some(path)))
}

fn destination_parent(chosen: &Path, private: &Path) -> Result<PathBuf> {
    let parent = chosen
        .canonicalize()
        .map_err(|e| err("Destino inválido", e))?;
    let private = private
        .canonicalize()
        .map_err(|e| err("Dados privados", e))?;
    if !parent.is_dir() || parent.starts_with(&private) {
        return Err("Escolha uma pasta fora dos dados internos do FaultQuill".into());
    }
    Ok(parent)
}

fn archive(path: &Path) -> Result<ZipArchive<File>> {
    ZipArchive::new(regular(path)?).map_err(|e| err("Arquivo ZIP inválido", e))
}

fn read_entry(zip: &mut ZipArchive<File>, name: &str, max: u64) -> Result<Vec<u8>> {
    let entry = zip.by_name(name).map_err(|e| err("Entrada ausente", e))?;
    if entry.size() > max {
        return Err("Entrada excede limite".into());
    }
    let mut bytes = Vec::new();
    entry
        .take(max + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| err("Ler entrada", e))?;
    if bytes.len() as u64 > max {
        return Err("Entrada excede limite".into());
    }
    Ok(bytes)
}

fn create_odt(items: &[DraftItem], stage: &Path, date: &str) -> Result<()> {
    let mut source = archive(&stage.join(ZIP))?;
    let observations: Vec<_> = items
        .iter()
        .map(|item| Observation {
            title: &item.title,
            text: &item.text,
            has_image: item.image_file.is_some(),
        })
        .collect();
    let out = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(stage.join(ODT))
        .map_err(|e| err("Criar ODT", e))?;
    let mut image_count = 0usize;
    let out = write_odt(out, date, &observations, |index| {
        if !items
            .get(index)
            .is_some_and(|item| item.image_file.is_some())
        {
            return Err("Índice de evidência inválido".into());
        }
        image_count += 1;
        read_entry(
            &mut source,
            &format!("imagens/{image_count:03}.png"),
            capture::MAX_PNG as u64,
        )
    })?;
    out.sync_all().map_err(|e| err("Sincronizar ODT", e))?;
    drop(out);
    let mut odt = archive(&stage.join(ODT))?;
    if odt.len() != 5 + image_count || source.len() != 1 + image_count {
        return Err("Quantidade de entradas divergente entre ODT e ZIP".into());
    }
    if read_entry(&mut odt, "mimetype", 128)? != MIME {
        return Err("Mimetype ODT inválido".into());
    }
    for name in [
        "content.xml",
        "styles.xml",
        "meta.xml",
        "META-INF/manifest.xml",
    ] {
        if read_entry(&mut odt, name, 16 * 1024 * 1024)?.is_empty() {
            return Err("XML vazio no ODT".into());
        }
    }
    for n in 1..=image_count {
        let expected = read_entry(
            &mut source,
            &format!("imagens/{n:03}.png"),
            capture::MAX_PNG as u64,
        )?;
        let actual = read_entry(
            &mut odt,
            &format!("Pictures/{n:04}.png"),
            capture::MAX_PNG as u64,
        )?;
        if actual != expected {
            return Err("Evidência divergente no ODT".into());
        }
    }
    Ok(())
}

fn file_uri(path: &Path) -> String {
    use std::fmt::Write as _;
    let mut uri = String::from("file://");
    for &b in path.as_os_str().as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~') {
            uri.push(char::from(b));
        } else {
            let _ = write!(uri, "%{b:02X}");
        }
    }
    uri
}

// Kill only the dedicated process group of this export, never the user's Writer.
fn stop_child(child: &mut Child) {
    if let Ok(pid) = i32::try_from(child.id()) {
        if pid > 0 {
            // SAFETY: child was started with process_group(0), PID is positive.
            unsafe {
                libc::kill(-pid, libc::SIGKILL);
            }
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

fn convert_pdf(stage: &Path) -> Result<()> {
    let profile = stage.join(".lo-profile");
    fs::DirBuilder::new()
        .mode(0o700)
        .create(&profile)
        .map_err(|e| err("Criar perfil do LibreOffice", e))?;
    let mut child = Command::new("/usr/bin/libreoffice")
        .arg(format!("-env:UserInstallation={}", file_uri(&profile)))
        .args([
            "--headless",
            "--nologo",
            "--nodefault",
            "--nofirststartwizard",
            "--norestore",
            "--convert-to",
            "pdf:writer_pdf_Export",
            "--outdir",
        ])
        .arg(stage)
        .arg(stage.join(ODT))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map_err(|e| {
            err(
                "Não foi possível iniciar LibreOffice; instale libreoffice-writer",
                e,
            )
        })?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) => return Err("LibreOffice falhou ao converter o PDF".into()),
            Ok(None) if start.elapsed() < TIMEOUT => std::thread::sleep(Duration::from_millis(100)),
            Ok(None) => {
                stop_child(&mut child);
                return Err("Conversão PDF excedeu 120 segundos; relatório mantido".into());
            }
            Err(e) => {
                stop_child(&mut child);
                return Err(err("Aguardar LibreOffice", e));
            }
        }
    }
    fs::remove_dir_all(profile).map_err(|e| err("Remover perfil temporário", e))?;
    Ok(())
}

// Sanity check, not a complete PDF parser. Real Writer/PDF QA is also required.
fn verify_pdf(path: &Path) -> Result<()> {
    let mut f = regular(path)?;
    let size = f.metadata().map_err(|e| err("Metadados PDF", e))?.len();
    if !(20..=MAX_PDF).contains(&size) {
        return Err("PDF vazio ou fora do limite".into());
    }
    let mut header = [0; 5];
    f.read_exact(&mut header)
        .map_err(|e| err("Cabeçalho PDF", e))?;
    if &header != b"%PDF-" {
        return Err("Cabeçalho PDF inválido".into());
    }
    let tail_len = size.min(2048) as usize;
    f.seek(SeekFrom::End(-(tail_len as i64)))
        .map_err(|e| err("Final PDF", e))?;
    let mut tail = vec![0; tail_len];
    f.read_exact(&mut tail).map_err(|e| err("Final PDF", e))?;
    while tail.last().is_some_and(u8::is_ascii_whitespace) {
        tail.pop();
    }
    if !tail.ends_with(b"%%EOF") {
        return Err("PDF incompleto".into());
    }
    // Only our private staged regular output is modified.
    f.set_permissions(fs::Permissions::from_mode(0o600))
        .map_err(|e| err("Permissões PDF", e))?;
    f.sync_all().map_err(|e| err("Sincronizar PDF", e))
}

fn rename_noreplace(from: &Path, to: &Path) -> Result<()> {
    let from = CString::new(from.as_os_str().as_bytes()).map_err(|_| "Caminho inválido")?;
    let to = CString::new(to.as_os_str().as_bytes()).map_err(|_| "Caminho inválido")?;
    // SAFETY: both CStrings live through the Linux syscall, flags forbid replacement.
    let rc = unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            from.as_ptr(),
            libc::AT_FDCWD,
            to.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    if rc != 0 {
        return Err(err(
            "Não foi possível publicar pasta sem sobrescrever; use um destino local compatível",
            io::Error::last_os_error(),
        ));
    }
    Ok(())
}

pub fn generate(
    items: &[DraftItem],
    draft: &Path,
    chosen: &Path,
    private: &Path,
    date: &str,
    now: u64,
) -> Result<PathBuf> {
    generate_with(items, draft, chosen, private, date, now, convert_pdf)
}

fn generate_with(
    items: &[DraftItem],
    draft: &Path,
    chosen: &Path,
    private: &Path,
    date: &str,
    now: u64,
    convert: impl FnOnce(&Path) -> Result<()>,
) -> Result<PathBuf> {
    let parent = destination_parent(chosen, private)?;
    preflight(items, draft)?;
    let final_path = parent.join(format!("Relatorio_{now}"));
    match fs::symlink_metadata(&final_path) {
        Ok(_) => {
            return Err(
                "Pasta de relatório já existe; escolha outro destino ou tente novamente".into(),
            )
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(err("Verificar destino", e)),
    }
    let mut guard = new_stage(&parent)?;
    let stage = guard.0.as_ref().ok_or("Pasta temporária indisponível")?;
    let zip_path = report::destination(&stage.join(ZIP), private)?;
    report::generate(items, draft, &zip_path, date)?;
    create_odt(items, stage, date)?;
    convert(stage)?;
    verify_pdf(&stage.join(PDF))?;
    let mut names = fs::read_dir(stage)
        .map_err(|e| err("Listar exportação", e))?
        .map(|entry| entry.map(|e| e.file_name()))
        .collect::<io::Result<Vec<_>>>()
        .map_err(|e| err("Listar exportação", e))?;
    names.sort();
    if names != [ODT, PDF, ZIP].map(std::ffi::OsString::from) {
        return Err("Exportação contém arquivos inesperados".into());
    }
    File::open(stage)
        .and_then(|f| f.sync_all())
        .map_err(|e| err("Sincronizar pasta temporária", e))?;
    rename_noreplace(stage, &final_path)?;
    guard.0 = None;
    File::open(&parent)
        .and_then(|f| f.sync_all())
        .map_err(|e| {
            err(
                "Pasta publicada, mas durabilidade não confirmada; rascunho preservado",
                e,
            )
        })?;
    Ok(final_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixture {
        _root: tempfile::TempDir,
        private: PathBuf,
        draft: PathBuf,
        out: PathBuf,
    }
    impl Fixture {
        fn new() -> Self {
            let root = tempfile::tempdir().unwrap();
            let private = root.path().join("private");
            let draft = private.join("draft");
            let out = root.path().join("saída com espaço #");
            fs::create_dir_all(&draft).unwrap();
            fs::create_dir(&out).unwrap();
            Self {
                _root: root,
                private,
                draft,
                out,
            }
        }
        fn items(&self) -> Vec<DraftItem> {
            fs::write(self.draft.join("img-0002.png"), capture::test_png()).unwrap();
            vec![
                DraftItem {
                    title: "Revisão <&>".into(),
                    text: "Descrição\nSegunda linha".into(),
                    image_file: None,
                },
                DraftItem {
                    title: "Print".into(),
                    text: String::new(),
                    image_file: Some("img-0002.png".into()),
                },
            ]
        }
        fn run(
            &self,
            items: &[DraftItem],
            convert: impl FnOnce(&Path) -> Result<()>,
        ) -> Result<PathBuf> {
            generate_with(
                items,
                &self.draft,
                &self.out,
                &self.private,
                "2026-12-14",
                123,
                convert,
            )
        }
        fn empty(&self) {
            assert_eq!(fs::read_dir(&self.out).unwrap().count(), 0);
        }
    }
    // Synthetic byte fixture tests transaction plumbing, not real PDF rendering.
    fn fake_pdf(stage: &Path) -> Result<()> {
        fs::write(
            stage.join(PDF),
            b"%PDF-1.7\nsynthetic test fixture\n%%EOF\n",
        )
        .map_err(|e| e.to_string())
    }
    #[test]
    fn publishes_three_and_preserves_source() {
        let f = Fixture::new();
        let items = f.items();
        let dest = f.run(&items, fake_pdf).unwrap();
        assert_eq!(fs::read_dir(&dest).unwrap().count(), 3);
        assert!(f.draft.join("img-0002.png").exists());
        assert!(dest.join(ODT).is_file());
        assert!(dest.join(ZIP).is_file());
        assert!(dest.join(PDF).is_file());
        assert!(f.run(&items, fake_pdf).is_err());
        assert_eq!(fs::read_dir(&f.out).unwrap().count(), 1);
    }
    #[test]
    fn conversion_failure_or_missing_or_invalid_pdf_leaves_no_partial_output() {
        let f = Fixture::new();
        let items = f.items();
        assert!(f.run(&items, |_| Err("conversion failed".into())).is_err());
        f.empty();
        assert!(f.run(&items, |_| Ok(())).is_err());
        f.empty();
        assert!(f
            .run(&items, |s| fs::write(s.join(PDF), b"bad")
                .map_err(|e| e.to_string()))
            .is_err());
        f.empty();
        assert!(f.draft.join("img-0002.png").exists());
    }
    #[test]
    fn publication_race_never_replaces_existing_folder() {
        let f = Fixture::new();
        let items = f.items();
        assert!(f
            .run(&items, |s| {
                let target = f.out.join("Relatorio_123");
                fs::create_dir(&target).unwrap();
                fs::write(target.join("original"), b"keep").unwrap();
                fake_pdf(s)
            })
            .is_err());
        assert_eq!(
            fs::read(f.out.join("Relatorio_123/original")).unwrap(),
            b"keep"
        );
        assert_eq!(fs::read_dir(&f.out).unwrap().count(), 1);
    }
    #[test]
    fn private_destination_and_symlink_evidence_rejected() {
        let f = Fixture::new();
        let items = f.items();
        assert!(destination_parent(&f.private, &f.private).is_err());
        let image = f.draft.join("img-0002.png");
        fs::remove_file(&image).unwrap();
        std::os::unix::fs::symlink("/etc/passwd", image).unwrap();
        assert!(f.run(&items, fake_pdf).is_err());
        f.empty();
    }
    #[test]
    fn profile_uri_escapes_spaces_and_hash() {
        assert_eq!(
            file_uri(Path::new("/tmp/a b#ç")),
            "file:///tmp/a%20b%23%C3%A7"
        );
    }
    #[test]
    #[ignore = "requires installed LibreOffice Writer; run explicitly on Ubuntu"]
    fn real_libreoffice_conversion() {
        let f = Fixture::new();
        let items = f.items();
        let path = generate(&items, &f.draft, &f.out, &f.private, "2026-12-14", 123).unwrap();
        verify_pdf(&path.join(PDF)).unwrap();
        assert_eq!(fs::read_dir(path).unwrap().count(), 3);
    }
}
