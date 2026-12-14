#[path = "findings.rs"]
pub mod findings;

use serde::{Deserialize, Serialize};
use std::{
    cell::Cell,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

pub type Result<T> = std::result::Result<T, String>;
const SCHEMA: u32 = 1;
const MAX_METADATA: u64 = 1024 * 1024;
const MAX_TIMESTAMP: u64 = 253_402_300_799; // 9999-12-31 UTC

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub output_root: PathBuf,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Registry {
    schema_version: u32,
    projects: Vec<Project>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatus {
    Active,
    Finalized,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Session {
    pub schema_version: u32,
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub status: SessionStatus,
    pub created_at_unix: u64,
    pub updated_at_unix: u64,
}

#[derive(Debug, Serialize)]
pub struct Workspace {
    pub projects: Vec<Project>,
    pub sessions: Vec<Session>,
    pub capture: Option<findings::CaptureState>,
    pub project_issues: Vec<ProjectIssue>,
    pub recovery_notes: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct ProjectIssue {
    pub project_id: String,
    pub message: String,
}

impl Workspace {
    pub fn active(&self) -> Option<&Session> {
        self.sessions
            .iter()
            .find(|s| s.status == SessionStatus::Active)
    }
}

pub struct Store {
    root: PathBuf,
    // The OS releases this advisory lock when the process terminates.
    _lock: File,
    recovery_blocked: Cell<bool>,
}

fn fail(context: &str) -> impl FnOnce(std::io::Error) -> String + '_ {
    move |e| format!("{context}: {}", e.kind())
}

fn private_dir(path: &Path) -> Result<()> {
    fs::DirBuilder::new()
        .mode(0o700)
        .create(path)
        .map_err(fail("Cannot create private directory"))
}

fn checked_dir(path: &Path) -> Result<()> {
    let m = fs::symlink_metadata(path).map_err(fail("Managed directory unavailable"))?;
    if !m.is_dir() || m.file_type().is_symlink() {
        return Err("Managed directory must be a real directory".into());
    }
    Ok(())
}

fn id() -> String {
    Uuid::new_v4().to_string()
}

fn valid_id(value: &str) -> bool {
    Uuid::parse_str(value).is_ok_and(|u| u.to_string() == value)
}

pub fn clean_label(value: &str) -> Result<String> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > 120 || value.chars().any(char::is_control) {
        return Err("Use 1–120 characters without control characters".into());
    }
    Ok(value.to_owned())
}

fn now() -> Result<u64> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "Invalid system clock")?
        .as_secs();
    if stamp > MAX_TIMESTAMP {
        return Err("Invalid system clock".into());
    }
    Ok(stamp)
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    let meta = fs::symlink_metadata(path).map_err(fail("Metadata unavailable"))?;
    if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > MAX_METADATA {
        return Err("Unsafe or oversized metadata file".into());
    }
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(fail("Cannot open metadata"))?
        .take(MAX_METADATA + 1)
        .read_to_end(&mut bytes)
        .map_err(fail("Cannot read metadata"))?;
    if bytes.len() as u64 > MAX_METADATA {
        return Err("Metadata exceeds the configured limit".into());
    }
    serde_json::from_slice(&bytes)
        .map_err(|_| "Invalid or unsupported metadata; no data was reset".into())
}

fn atomic_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|_| "Cannot encode metadata")?;
    if bytes.len() as u64 > MAX_METADATA {
        return Err("Metadata exceeds the configured limit".into());
    }
    let parent = path.parent().ok_or("Missing parent directory")?;
    checked_dir(parent)?;
    match fs::symlink_metadata(path) {
        Ok(meta) if !meta.is_file() || meta.file_type().is_symlink() => {
            return Err("Unsafe metadata destination".into())
        }
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(fail("Cannot inspect metadata destination")(e)),
    }
    let temp = parent.join(format!(".tmp-{}", id()));
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)
        .map_err(fail("Cannot stage metadata"))?;
    let result = (|| -> std::io::Result<()> {
        f.write_all(&bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&temp, path)?;
        Ok(())
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&temp);
        return Err(fail("Cannot commit metadata")(e));
    }
    // Rename is the commit point. Directory fsync failures are surfaced; a retry
    // must re-read the canonical files instead of repeating an assumed mutation.
    sync_dir(parent)
}

fn sync_dir(path: &Path) -> Result<()> {
    File::open(path).and_then(|f| f.sync_all()).map_err(fail(
        "Directory sync failed; reload workspace before retrying",
    ))
}

fn project_dir(project: &Project) -> Result<PathBuf> {
    if !valid_id(&project.id) || !project.output_root.is_absolute() {
        return Err("Invalid project metadata".into());
    }
    let root = fs::canonicalize(&project.output_root).map_err(fail("Output folder unavailable"))?;
    if root != project.output_root {
        return Err("Output folder changed; restore its original location".into());
    }
    checked_dir(&root)?;
    let dir = root.join(&project.id);
    checked_dir(&dir)?;
    Ok(dir)
}

impl Store {
    pub fn open(root: PathBuf) -> Result<Self> {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&root)
            .map_err(fail("Cannot initialize application data"))?;
        checked_dir(&root)?;
        let lock_path = root.join("workspace.lock");
        match fs::symlink_metadata(&lock_path) {
            Ok(m) if !m.is_file() || m.file_type().is_symlink() => {
                return Err("Unsafe workspace lock".into())
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(fail("Cannot inspect workspace lock")(e)),
        }
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(lock_path)
            .map_err(fail("Cannot open workspace lock"))?;
        lock.try_lock().map_err(|_| {
            "Workspace is locked by another instance or filesystem locking failed".to_string()
        })?;
        Ok(Self {
            root,
            _lock: lock,
            recovery_blocked: Cell::new(false),
        })
    }

    fn registry(&self) -> Result<Registry> {
        let path = self.root.join("projects.json");
        match fs::symlink_metadata(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Registry {
                    schema_version: SCHEMA,
                    projects: vec![],
                })
            }
            Err(e) => return Err(fail("Cannot inspect project registry")(e)),
            Ok(_) => {}
        }
        let r: Registry = read_json(&path)?;
        if r.schema_version != SCHEMA {
            return Err("Unsupported project registry schema".into());
        }
        let mut ids = std::collections::HashSet::new();
        for p in &r.projects {
            if !valid_id(&p.id)
                || !ids.insert(&p.id)
                || clean_label(&p.name)? != p.name
                || !p.output_root.is_absolute()
            {
                return Err("Invalid project registry".into());
            }
        }
        Ok(r)
    }

    pub fn snapshot(&self) -> Result<Workspace> {
        if self.recovery_blocked.get() {
            return Err("Workspace is read-only; resolve recovery issues and reload".into());
        }
        self.scan(false)
    }

    pub fn recover_snapshot(&self) -> Result<Workspace> {
        let result = self.scan(true);
        self.recovery_blocked.set(match &result {
            Ok(ws) => !ws.project_issues.is_empty(),
            Err(_) => true,
        });
        result.map(findings::reports::after_recovery)
    }

    fn scan(&self, recover: bool) -> Result<Workspace> {
        let r = self.registry()?;
        let mut sessions = Vec::new();
        let mut issues = Vec::new();
        let mut notes = Vec::new();
        if recover {
            findings::quarantine(&self.root, &self.root, ".tmp-", &mut notes)?;
        }
        let mut capture = None;
        for p in &r.projects {
            let scan = (|| -> Result<(Vec<Session>, Option<findings::CaptureState>)> {
                let dir = project_dir(p)?;
                if recover {
                    for prefix in [".pending-", ".discarded-", ".tmp-"] {
                        findings::quarantine(&dir, &dir, prefix, &mut notes)?;
                    }
                }
                let mut project_sessions = Vec::new();
                let mut project_capture = None;
                for entry in fs::read_dir(&dir).map_err(fail("Cannot list project sessions"))? {
                    let entry = entry.map_err(fail("Cannot inspect session entry"))?;
                    let name = entry.file_name();
                    let Some(name) = name.to_str() else { continue };
                    if !valid_id(name) {
                        continue;
                    }
                    checked_dir(&entry.path())?;
                    let s: Session = read_json(&entry.path().join("session.json"))?;
                    if s.schema_version != SCHEMA
                        || s.id != name
                        || s.project_id != p.id
                        || clean_label(&s.title)? != s.title
                        || s.updated_at_unix < s.created_at_unix
                        || s.updated_at_unix > MAX_TIMESTAMP
                    {
                        return Err("Invalid session metadata; no data was reset".into());
                    }
                    if recover {
                        findings::recover_session(&entry.path(), &s, &mut notes)?;
                    }
                    let state = findings::state_for_dir(&entry.path(), &s.id)?;
                    if s.status == SessionStatus::Active {
                        if project_capture.is_some() {
                            return Err("Multiple active sessions detected".into());
                        }
                        project_capture = Some(state);
                    } else if state.draft_count != 0 {
                        return Err("Finalized session contains a pending draft".into());
                    }
                    project_sessions.push(s);
                }
                Ok((project_sessions, project_capture))
            })();
            match scan {
                Ok((mut ss, c)) => {
                    if c.is_some() && capture.is_some() {
                        return Err(
                            "Multiple active sessions detected; resolve metadata before continuing"
                                .into(),
                        );
                    }
                    if c.is_some() {
                        capture = c;
                    }
                    sessions.append(&mut ss);
                }
                Err(message) if recover => issues.push(ProjectIssue {
                    project_id: p.id.clone(),
                    message,
                }),
                Err(message) => return Err(message),
            }
        }
        sessions.sort_by(|a, b| {
            b.created_at_unix
                .cmp(&a.created_at_unix)
                .then_with(|| a.id.cmp(&b.id))
        });
        Ok(Workspace {
            projects: r.projects,
            sessions,
            capture,
            project_issues: issues,
            recovery_notes: notes,
        })
    }

    pub fn create_project(&self, name: &str, selected_root: &Path) -> Result<Workspace> {
        let name = clean_label(name)?;
        let mut registry = self.registry()?;
        self.snapshot()?;
        if registry
            .projects
            .iter()
            .any(|p| p.name.to_lowercase() == name.to_lowercase())
        {
            return Err("A project with that name already exists".into());
        }
        let root = fs::canonicalize(selected_root).map_err(fail("Cannot resolve output folder"))?;
        checked_dir(&root)?;
        if root.to_str().is_none() {
            return Err("Choose an output folder with a UTF-8 path".into());
        }
        let project = Project {
            id: id(),
            name,
            output_root: root,
        };
        private_dir(&project.output_root.join(&project.id))?;
        sync_dir(&project.output_root)?;
        registry.projects.push(project);
        atomic_json(&self.root.join("projects.json"), &registry)?;
        self.snapshot()
    }

    pub fn start_session(&self, project_id: &str, title: &str) -> Result<Workspace> {
        let title = clean_label(title)?;
        let ws = self.snapshot()?;
        if ws.active().is_some() {
            return Err("Finalize the active session first".into());
        }
        let p = ws
            .projects
            .iter()
            .find(|p| p.id == project_id)
            .ok_or("Unknown project")?;
        let dir = project_dir(p)?;
        let stamp = now()?;
        let session = Session {
            schema_version: SCHEMA,
            id: id(),
            project_id: p.id.clone(),
            title,
            status: SessionStatus::Active,
            created_at_unix: stamp,
            updated_at_unix: stamp,
        };
        let stage = dir.join(format!(".pending-{}", session.id));
        private_dir(&stage)?;
        // On error the unpublished stage is left for inspection on reload.
        atomic_json(&stage.join("session.json"), &session)?;
        let destination = dir.join(&session.id);
        if destination.exists() {
            return Err("Session ID collision".into());
        }
        fs::rename(&stage, &destination).map_err(fail("Cannot publish session"))?;
        sync_dir(&dir)?;
        self.snapshot()
            .map(|ws| findings::reports::after_change(ws, &session.id))
    }

    pub fn finalize_session(&self, session_id: &str) -> Result<Workspace> {
        let ws = self.snapshot()?;
        let mut s = ws
            .active()
            .filter(|s| s.id == session_id)
            .cloned()
            .ok_or("That session is not active")?;
        if ws
            .capture
            .as_ref()
            .is_some_and(|state| state.draft_count > 0)
        {
            return Err("Save or discard the pending finding before finalizing".into());
        }
        let p = ws
            .projects
            .iter()
            .find(|p| p.id == s.project_id)
            .ok_or("Unknown project")?;
        let dir = project_dir(p)?.join(&s.id);
        checked_dir(&dir)?;
        s.status = SessionStatus::Finalized;
        s.updated_at_unix = now()?.max(s.updated_at_unix);
        atomic_json(&dir.join("session.json"), &s)?;
        self.snapshot()
            .map(|ws| findings::reports::after_change(ws, session_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{symlink, PermissionsExt};

    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!("faultquill-test-{}", id()));
            private_dir(&path).unwrap();
            Self(path)
        }
        fn setup(&self) -> (Store, PathBuf) {
            let out = self.0.join("output");
            private_dir(&out).unwrap();
            (Store::open(self.0.join("state")).unwrap(), out)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn label_validation() {
        assert_eq!(clean_label("  Raycode  ").unwrap(), "Raycode");
        assert!(clean_label(" ").is_err());
        assert!(clean_label("a\nb").is_err());
        assert!(clean_label(&"x".repeat(121)).is_err());
    }
    #[test]
    fn project_creation_and_duplicates() {
        let tmp = Temp::new();
        let (store, out) = tmp.setup();
        let ws = store.create_project("Raycode", &out).unwrap();
        assert_eq!(ws.projects.len(), 1);
        assert!(valid_id(&ws.projects[0].id));
        assert!(out.join(&ws.projects[0].id).is_dir());
        assert!(store.create_project("raycode", &out).is_err());
        assert_eq!(store.snapshot().unwrap().projects.len(), 1);
    }
    #[test]
    fn sessions_are_global_and_finalization_rejects_stale_ids() {
        let tmp = Temp::new();
        let (store, out) = tmp.setup();
        store.create_project("Raycode", &out).unwrap();
        let ws = store.create_project("CopperLid", &out).unwrap();
        let p1 = &ws.projects[0].id;
        let p2 = &ws.projects[1].id;
        assert!(store.start_session("../bad", "Review").is_err());
        let ws = store.start_session(p1, "Review").unwrap();
        let sid = &ws.active().unwrap().id;
        assert!(store.start_session(p2, "Other").is_err());
        assert!(store.finalize_session("wrong").is_err());
        assert!(store.finalize_session(sid).unwrap().active().is_none());
        assert!(store.finalize_session(sid).is_err());
        assert!(store.start_session(p2, "Other").unwrap().active().is_some());
    }
    #[test]
    fn restart_restores_active_session_and_private_files() {
        let tmp = Temp::new();
        let (store, out) = tmp.setup();
        let ws = store.create_project("Raycode", &out).unwrap();
        let pid = &ws.projects[0].id;
        let ws = store.start_session(pid, "Review").unwrap();
        let sid = &ws.active().unwrap().id;
        let path = out.join(pid).join(sid).join("session.json");
        assert_eq!(
            fs::metadata(path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        drop(store);
        let reopened = Store::open(tmp.0.join("state")).unwrap();
        assert_eq!(&reopened.snapshot().unwrap().active().unwrap().id, sid);
    }
    #[test]
    fn second_writer_is_rejected() {
        let tmp = Temp::new();
        let (store, _) = tmp.setup();
        assert!(Store::open(tmp.0.join("state")).is_err());
        drop(store);
        assert!(Store::open(tmp.0.join("state")).is_ok());
    }
    #[test]
    fn corrupt_metadata_is_not_reset() {
        let tmp = Temp::new();
        let (store, out) = tmp.setup();
        store.create_project("Raycode", &out).unwrap();
        let path = tmp.0.join("state/projects.json");
        fs::write(&path, b"broken").unwrap();
        assert!(store.snapshot().is_err());
        assert!(store.create_project("Other", &out).is_err());
        assert_eq!(fs::read(path).unwrap(), b"broken");
    }
    #[test]
    fn refuses_symlink_session_and_missing_root() {
        let tmp = Temp::new();
        let (store, out) = tmp.setup();
        let ws = store.create_project("Raycode", &out).unwrap();
        let pdir = out.join(&ws.projects[0].id);
        let bad = pdir.join(id());
        symlink(&tmp.0, &bad).unwrap();
        assert!(store.snapshot().is_err());
        fs::remove_file(bad).unwrap();
        fs::rename(&out, tmp.0.join("moved")).unwrap();
        assert!(store.snapshot().is_err());
    }
    #[test]
    fn ignores_unpublished_stages() {
        let tmp = Temp::new();
        let (store, out) = tmp.setup();
        let ws = store.create_project("Raycode", &out).unwrap();
        private_dir(
            &out.join(&ws.projects[0].id)
                .join(format!(".pending-{}", id())),
        )
        .unwrap();
        assert!(store.snapshot().unwrap().sessions.is_empty());
    }
    #[test]
    fn unavailable_project_does_not_hide_healthy_history_but_blocks_writes() {
        let tmp = Temp::new();
        let (store, out) = tmp.setup();
        let other = tmp.0.join("other");
        private_dir(&other).unwrap();
        let ws = store.create_project("Raycode", &out).unwrap();
        let pid = ws.projects[0].id.clone();
        store.create_project("CopperLid", &other).unwrap();
        let ws = store.start_session(&pid, "Review").unwrap();
        let sid = ws.active().unwrap().id.clone();
        fs::rename(&other, tmp.0.join("moved")).unwrap();
        let ws = store.recover_snapshot().unwrap();
        assert_eq!(ws.project_issues.len(), 1);
        assert_eq!(ws.active().unwrap().id, sid);
        assert!(store.finalize_session(&sid).is_err());
        fs::rename(tmp.0.join("moved"), &other).unwrap();
        assert!(store.recover_snapshot().unwrap().project_issues.is_empty());
        store.finalize_session(&sid).unwrap();
    }
}
