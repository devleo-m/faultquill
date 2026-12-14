use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

pub type Result<T> = std::result::Result<T, String>;

const MAX_DRAFT_JSON: u64 = 512 * 1024;
const MAX_ITEMS: usize = 9_999;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DraftItem {
    pub title: String,
    pub text: String,
    pub image_file: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct DraftFile {
    items: Vec<DraftItem>,
}

#[derive(Debug, Serialize)]
pub struct ReportState {
    pub active: bool,
    pub item_count: usize,
}

pub struct Store {
    draft_dir: PathBuf,
    _instance_lock: File,
}

fn fail(ctx: &str) -> impl FnOnce(std::io::Error) -> String + '_ {
    move |e| format!("{ctx}: {}", e.kind())
}

fn private_dir(path: &Path) -> Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
        .map_err(fail("Cannot create directory"))
}

fn new_id() -> String {
    Uuid::new_v4().to_string()
}

pub fn now_unix() -> Result<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .map_err(|_| "Invalid system clock".into())
}

impl Store {
    pub fn open(data_dir: &Path) -> Result<Self> {
        private_dir(data_dir)?;
        let instance_lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(data_dir.join(".faultquill.lock"))
            .map_err(fail("Cannot open instance lock"))?;
        instance_lock.try_lock().map_err(|e| {
            format!("FaultQuill já está aberto ou não foi possível bloquear os dados: {e}")
        })?;
        let draft_dir = data_dir.join("draft");
        private_dir(&draft_dir)?;
        let store = Self {
            draft_dir,
            _instance_lock: instance_lock,
        };
        store.cleanup_tmp();
        Ok(store)
    }

    // Remove leftover .tmp- files from interrupted writes (best-effort, never fatal).
    fn cleanup_tmp(&self) {
        if let Ok(entries) = fs::read_dir(&self.draft_dir) {
            for entry in entries.flatten() {
                if entry.file_name().to_string_lossy().starts_with(".tmp-") {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }
    }

    fn draft_path(&self) -> PathBuf {
        self.draft_dir.join("report.json")
    }

    fn read_draft(&self) -> Result<Option<DraftFile>> {
        let path = self.draft_path();
        match fs::symlink_metadata(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(fail("Cannot inspect draft")(e)),
            Ok(m) => {
                if !m.is_file() || m.file_type().is_symlink() || m.len() > MAX_DRAFT_JSON {
                    return Err("Unsafe or oversized draft file".into());
                }
            }
        }
        let mut bytes = Vec::new();
        File::open(&path)
            .map_err(fail("Cannot open draft"))?
            .take(MAX_DRAFT_JSON + 1)
            .read_to_end(&mut bytes)
            .map_err(fail("Cannot read draft"))?;
        let d: DraftFile =
            serde_json::from_slice(&bytes).map_err(|_| String::from("Invalid draft format"))?;
        Ok(Some(d))
    }

    fn write_draft(&self, draft: &DraftFile) -> Result<()> {
        let bytes = serde_json::to_vec_pretty(draft).map_err(|_| "Cannot encode draft")?;
        if bytes.len() as u64 > MAX_DRAFT_JSON {
            return Err("Draft metadata too large".into());
        }
        let temp = self.draft_dir.join(format!(".tmp-{}", new_id()));
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temp)
            .map_err(fail("Cannot stage draft"))?;
        let result = (|| -> std::io::Result<()> {
            f.write_all(&bytes)?;
            f.sync_all()?;
            drop(f);
            fs::rename(&temp, self.draft_path())?;
            Ok(())
        })();
        if let Err(e) = result {
            let _ = fs::remove_file(&temp);
            return Err(fail("Cannot commit draft")(e));
        }
        Ok(())
    }

    pub fn get_state(&self) -> Result<ReportState> {
        let draft = self.read_draft()?;
        Ok(ReportState {
            active: draft.is_some(),
            item_count: draft.map(|d| d.items.len()).unwrap_or(0),
        })
    }

    pub fn start_report(&self) -> Result<ReportState> {
        if self.read_draft()?.is_some() {
            return Err("A report is already active".into());
        }
        self.write_draft(&DraftFile { items: vec![] })?;
        self.get_state()
    }

    pub fn add_item(
        &self,
        title: String,
        text: String,
        image_bytes: Option<Vec<u8>>,
    ) -> Result<ReportState> {
        let mut draft = self
            .read_draft()?
            .ok_or("No active report; start one first")?;
        if draft.items.len() >= MAX_ITEMS {
            return Err("Maximum item count reached".into());
        }
        let image_file = if let Some(bytes) = image_bytes {
            crate::capture::validate_png(&bytes)?;
            let name = format!("img-{:04}.png", draft.items.len() + 1);
            let path = self.draft_dir.join(&name);
            let tmp_path = self.draft_dir.join(format!(".tmp-{}", new_id()));
            let mut f = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .custom_flags(libc::O_NOFOLLOW)
                .open(&tmp_path)
                .map_err(fail("Cannot save evidence image"))?;
            let write_result = (|| -> std::io::Result<()> {
                f.write_all(&bytes)?;
                f.sync_all()?;
                drop(f);
                fs::rename(&tmp_path, &path)?;
                Ok(())
            })();
            if let Err(e) = write_result {
                let _ = fs::remove_file(&tmp_path);
                return Err(fail("Cannot save evidence image")(e));
            }
            Some(name)
        } else {
            None
        };
        let title = title.trim().to_owned();
        let text = text.trim().to_owned();
        if title.is_empty() && text.is_empty() && image_file.is_none() {
            return Err("Item must have at least a title, text, or image".into());
        }
        draft.items.push(DraftItem {
            title,
            text,
            image_file: image_file.clone(),
        });
        if let Err(e) = self.write_draft(&draft) {
            if let Some(ref name) = image_file {
                let _ = fs::remove_file(self.draft_dir.join(name));
            }
            return Err(e);
        }
        self.get_state()
    }

    pub fn cancel_report(&self) -> Result<()> {
        // Move draft to recovery rather than hard-delete.
        let path = self.draft_path();
        if !path.exists() {
            return Ok(());
        }
        let recovery = self.draft_dir.join(format!(".recovery-{}", new_id()));
        fs::create_dir_all(&recovery).map_err(fail("Cannot create recovery dir"))?;
        for entry in fs::read_dir(&self.draft_dir).map_err(fail("Cannot list draft directory"))? {
            let entry = entry.map_err(fail("Cannot read draft entry"))?;
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name == ".tmp" || name.starts_with(".tmp-") || name.starts_with(".recovery") {
                continue;
            }
            let dst = recovery.join(entry.file_name());
            fs::rename(entry.path(), dst).map_err(fail("Cannot move draft to recovery"))?;
        }
        Ok(())
    }

    pub fn take_draft(&self) -> Result<Option<(Vec<DraftItem>, PathBuf)>> {
        let draft = match self.read_draft()? {
            Some(d) => d,
            None => return Ok(None),
        };
        Ok(Some((draft.items, self.draft_dir.clone())))
    }

    /// Call only after a durable, verified ZIP has been published.
    /// Caller holds the same Store mutex used to read the snapshot and export.
    pub fn complete_export(&self) -> Result<()> {
        let draft = self.read_draft()?.ok_or("Nenhum relatório ativo")?;
        let marker = self.draft_dir.join(format!(".completed-{}.json", new_id()));
        // Commit point: the active manifest disappears atomically on the same filesystem.
        fs::rename(self.draft_path(), &marker).map_err(fail(
            "ZIP criado, mas não foi possível encerrar o relatório; rascunho mantido",
        ))?;
        // Never report ordinary export failure after the commit point; ZIP is already durable.
        // If this sync fails, retain marker and all images, do not perform cleanup.
        if let Err(e) = File::open(&self.draft_dir).and_then(|dir| dir.sync_all()) {
            eprintln!(
                "FaultQuill: ZIP salvo; dados locais retidos por falha de sincronização: {e}"
            );
            return Ok(());
        }
        let mut cleanup_ok = true;
        for (i, item) in draft.items.iter().enumerate() {
            if let Some(name) = &item.image_file {
                // Never remove arbitrary paths even if metadata was modified.
                if name != &format!("img-{:04}.png", i + 1) {
                    cleanup_ok = false;
                    continue;
                }
                if let Err(e) = fs::remove_file(self.draft_dir.join(name)) {
                    if e.kind() != std::io::ErrorKind::NotFound {
                        cleanup_ok = false;
                        eprintln!("FaultQuill: ZIP salvo; evidência local não removida: {e}");
                    }
                }
            }
        }
        if cleanup_ok {
            if let Err(e) = fs::remove_file(&marker) {
                eprintln!("FaultQuill: ZIP salvo; manifesto de conclusão retido: {e}");
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tmp(PathBuf);
    impl Tmp {
        fn new(label: &str) -> Self {
            let p = std::env::temp_dir().join(format!("fq-test-{label}-{}", Uuid::new_v4()));
            fs::create_dir_all(&p).unwrap();
            Self(p)
        }
        fn store(&self) -> Store {
            Store::open(&self.0).unwrap()
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn start_and_state() {
        let tmp = Tmp::new("start");
        let s = tmp.store();
        let state = s.get_state().unwrap();
        assert!(!state.active);
        assert_eq!(state.item_count, 0);

        s.start_report().unwrap();
        let state = s.get_state().unwrap();
        assert!(state.active);
        assert_eq!(state.item_count, 0);

        assert!(s.start_report().is_err(), "double start should fail");
    }

    #[test]
    fn add_text_items_and_persist() {
        let tmp = Tmp::new("add");
        let s = tmp.store();
        s.start_report().unwrap();

        s.add_item("Primeiro".into(), "Texto 1".into(), None)
            .unwrap();
        s.add_item("Segundo".into(), "Texto 2".into(), None)
            .unwrap();
        let state = s.add_item("Terceiro".into(), String::new(), None).unwrap();
        assert_eq!(state.item_count, 3);

        // Survives re-open
        drop(s);
        let s2 = tmp.store();
        let state = s2.get_state().unwrap();
        assert!(state.active);
        assert_eq!(state.item_count, 3);
    }

    #[test]
    fn add_item_with_image() {
        let tmp = Tmp::new("img");
        let s = tmp.store();
        s.start_report().unwrap();

        let png = crate::capture::test_png();
        let state = s
            .add_item("Com imagem".into(), "desc".into(), Some(png))
            .unwrap();
        assert_eq!(state.item_count, 1);
        // Images are saved inside the draft subdirectory
        assert!(tmp.0.join("draft/img-0001.png").exists());
    }

    #[test]
    fn add_item_rejects_invalid_png() {
        let tmp = Tmp::new("badpng");
        let s = tmp.store();
        s.start_report().unwrap();
        assert!(s
            .add_item("x".into(), String::new(), Some(b"not-a-png".to_vec()))
            .is_err());
    }

    #[test]
    fn add_item_requires_content() {
        let tmp = Tmp::new("empty");
        let s = tmp.store();
        s.start_report().unwrap();
        assert!(s.add_item(String::new(), String::new(), None).is_err());
    }

    #[test]
    fn cancel_moves_to_recovery() {
        let tmp = Tmp::new("cancel");
        let s = tmp.store();
        s.start_report().unwrap();
        s.add_item("x".into(), "y".into(), None).unwrap();
        s.cancel_report().unwrap();

        assert!(!s.get_state().unwrap().active);

        // Recovery dirs live inside the draft subdirectory
        let draft_dir = tmp.0.join("draft");
        let recovery_dirs: Vec<_> = fs::read_dir(&draft_dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().starts_with(".recovery"))
            .collect();
        assert!(!recovery_dirs.is_empty(), "recovery dir must exist");
    }

    #[test]
    fn take_draft_is_non_destructive() {
        let tmp = Tmp::new("take");
        let s = tmp.store();
        s.start_report().unwrap();
        s.add_item("A".into(), "B".into(), None).unwrap();

        let (items, _dir) = s.take_draft().unwrap().unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "A");

        assert!(s.get_state().unwrap().active, "still active after take");
    }

    #[test]
    fn no_active_report_returns_none_from_take() {
        let tmp = Tmp::new("notake");
        let s = tmp.store();
        assert!(s.take_draft().unwrap().is_none());
    }

    #[test]
    fn exclusive_instance_lock() {
        let tmp = Tmp::new("instance-lock");
        let first = tmp.store();
        assert!(Store::open(&tmp.0).is_err());
        drop(first);
        assert!(Store::open(&tmp.0).is_ok());
    }

    #[test]
    fn zip_completion_preserves_legacy_recovery_and_allows_new_report() {
        let tmp = Tmp::new("zip-complete");
        let s = tmp.store();
        let legacy = tmp.0.join("draft/.recovery-existing");
        fs::create_dir(&legacy).unwrap();
        fs::write(legacy.join("old.txt"), b"keep").unwrap();
        s.start_report().unwrap();
        s.add_item("x".into(), "y".into(), Some(crate::capture::test_png()))
            .unwrap();
        let (items, dir) = s.take_draft().unwrap().unwrap();
        let dest = tmp.0.join("complete.zip");
        crate::report::generate(&items, &dir, &dest, "2026-12-14").unwrap();
        s.complete_export().unwrap();
        assert!(!s.get_state().unwrap().active);
        assert!(dest.exists());
        assert!(!dir.join("img-0001.png").exists());
        assert_eq!(fs::read(legacy.join("old.txt")).unwrap(), b"keep");
        s.start_report().unwrap();
        assert_eq!(s.get_state().unwrap().item_count, 0);
    }

    #[test]
    fn failed_zip_does_not_retire_draft() {
        let tmp = Tmp::new("zip-fail");
        let s = tmp.store();
        s.start_report().unwrap();
        s.add_item("x".into(), "y".into(), Some(crate::capture::test_png()))
            .unwrap();
        let dest = tmp.0.join("existing.zip");
        fs::write(&dest, b"old").unwrap();
        let (items, dir) = s.take_draft().unwrap().unwrap();
        assert!(crate::report::generate(&items, &dir, &dest, "2026-12-14").is_err());
        drop(s);
        let s = tmp.store();
        assert!(s.get_state().unwrap().active);
        assert_eq!(s.get_state().unwrap().item_count, 1);
        assert!(dir.join("img-0001.png").exists());
        assert_eq!(fs::read(dest).unwrap(), b"old");
    }
}
