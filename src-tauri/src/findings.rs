use super::*;
use crate::capture::{validate_png, CaptureProvider, MAX_PNG};

const MAX_EVIDENCE: usize = 8;
const MAX_FINDINGS: u32 = 999_999;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FindingInput {
    pub description: String,
    pub expected: String,
    pub category: String,
    pub severity: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Evidence {
    file: String,
    width: u32,
    height: u32,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Finding {
    schema_version: u32,
    id: String,
    session_id: String,
    created_at_unix: u64,
    input: FindingInput,
    evidence: Vec<Evidence>,
}

#[derive(Debug, Serialize)]
pub struct CommittedFinding {
    pub id: String,
    pub input: FindingInput,
    pub evidence_count: usize,
    pub created_at_unix: u64,
}

#[derive(Debug, Serialize)]
pub struct CaptureState {
    pub draft_count: usize,
    pub findings: Vec<CommittedFinding>,
    pub draft_input: Option<FindingInput>,
}

fn optional_dir(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => {
            checked_dir(path)?;
            Ok(true)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(fail("Cannot inspect evidence directory")(e)),
    }
}

fn ensure_dir(path: &Path) -> Result<()> {
    if !optional_dir(path)? {
        private_dir(path)?;
        sync_dir(path.parent().ok_or("Missing evidence parent")?)?;
    }
    Ok(())
}

fn evidence_name(index: usize) -> String {
    format!("evidence-{index:02}.png")
}
fn finding_name(index: u32) -> String {
    format!("FQ-{index:03}")
}

fn evidence_paths(dir: &Path) -> Result<Vec<PathBuf>> {
    if !optional_dir(dir)? {
        return Ok(vec![]);
    }
    let mut files = vec![];
    for entry in fs::read_dir(dir).map_err(fail("Cannot list draft evidence"))? {
        let entry = entry.map_err(fail("Cannot inspect evidence"))?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            return Err("Invalid evidence filename".into());
        };
        if name == "finding.json" || name.starts_with(".tmp-") {
            continue;
        }
        if !(1..=MAX_EVIDENCE).any(|i| name == evidence_name(i)) {
            return Err("Unexpected file in evidence directory".into());
        }
        let m = fs::symlink_metadata(entry.path()).map_err(fail("Cannot inspect evidence"))?;
        if !m.is_file() || m.file_type().is_symlink() || m.len() > MAX_PNG as u64 {
            return Err("Unsafe or oversized evidence".into());
        }
        files.push(entry.path());
    }
    files.sort();
    for (i, file) in files.iter().enumerate() {
        if file.file_name().and_then(|n| n.to_str()) != Some(evidence_name(i + 1).as_str()) {
            return Err("Evidence numbering is inconsistent".into());
        }
    }
    Ok(files)
}

fn valid_finding_id(id: &str) -> Option<u32> {
    id.strip_prefix("FQ-")
        .and_then(|v| v.parse::<u32>().ok())
        .filter(|n| *n > 0 && *n <= MAX_FINDINGS && finding_name(*n) == id)
}

fn cleanup_tmp_files(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if name.starts_with(".tmp-") {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn read_findings(dir: &Path) -> Result<Vec<CommittedFinding>> {
    if !optional_dir(dir)? {
        return Ok(vec![]);
    }
    let mut findings = vec![];
    for entry in fs::read_dir(dir).map_err(fail("Cannot list findings"))? {
        let entry = entry.map_err(fail("Cannot inspect finding"))?;
        let name = entry.file_name();
        let name = name.to_str().ok_or("Invalid finding directory name")?;
        valid_finding_id(name).ok_or("Unexpected finding directory")?;
        checked_dir(&entry.path())?;
        let json_path = entry.path().join("finding.json");
        let metadata = fs::symlink_metadata(&json_path)
            .map_err(fail("Finding metadata unavailable"))?;
        if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > MAX_METADATA
        {
            return Err("Unsafe finding metadata".into());
        }
        let f: Finding = read_json(&json_path)?;
        if f.schema_version != SCHEMA || f.id != name {
            return Err("Invalid finding metadata; no data was reset".into());
        }
        let evidence_count = f.evidence.len();
        findings.push(CommittedFinding {
            id: f.id,
            input: f.input,
            evidence_count,
            created_at_unix: f.created_at_unix,
        });
    }
    findings.sort_by(|a, b| {
        valid_finding_id(&a.id)
            .unwrap_or(0)
            .cmp(&valid_finding_id(&b.id).unwrap_or(0))
    });
    Ok(findings)
}

pub(super) fn state_for_dir(dir: &Path) -> Result<CaptureState> {
    checked_dir(dir)?;
    let draft = dir.join(".draft");
    if optional_dir(&draft)? {
        cleanup_tmp_files(&draft);
    }
    let files = evidence_paths(&draft)?;
    let draft_input = if files.is_empty() {
        None
    } else {
        match fs::symlink_metadata(draft.join("finding.json")) {
            Ok(_) => Some(read_json::<Finding>(&draft.join("finding.json"))?.input),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(fail("Cannot inspect draft text")(e)),
        }
    };
    Ok(CaptureState {
        draft_count: files.len(),
        findings: read_findings(&dir.join("findings"))?,
        draft_input,
    })
}

fn clean_text(value: &str, required: bool) -> Result<String> {
    let value = value.trim();
    if (required && value.is_empty())
        || value.len() > 16 * 1024
        || value
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err("Use valid text of at most 16 KiB; description is required".into());
    }
    Ok(value.to_owned())
}

fn clean_input(input: FindingInput) -> Result<FindingInput> {
    if !["", "visual", "functional", "usability", "other"].contains(&input.category.as_str())
        || !["", "low", "medium", "high", "critical"].contains(&input.severity.as_str())
    {
        return Err("Invalid finding classification".into());
    }
    Ok(FindingInput {
        description: clean_text(&input.description, true)?,
        expected: clean_text(&input.expected, false)?,
        category: input.category,
        severity: input.severity,
    })
}

fn write_png(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().ok_or("Missing evidence parent")?;
    checked_dir(parent)?;
    let stage = parent.join(format!(".tmp-{}", id()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&stage)
        .map_err(fail("Cannot stage evidence"))?;
    let result = (|| -> std::io::Result<()> {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        // Hard link publishes without replacing an existing destination.
        fs::hard_link(&stage, path)?;
        fs::remove_file(&stage)?;
        Ok(())
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&stage);
        return Err(fail("Evidence write failed; reload workspace")(e));
    }
    sync_dir(parent)
}

impl Store {
    fn active_dir(&self, session_id: &str) -> Result<PathBuf> {
        let ws = self.snapshot()?;
        let session = ws
            .active()
            .filter(|s| s.id == session_id)
            .ok_or("That session is not active")?;
        let project = ws
            .projects
            .iter()
            .find(|p| p.id == session.project_id)
            .ok_or("Unknown project")?;
        let dir = project_dir(project)?.join(&session.id);
        checked_dir(&dir)?;
        Ok(dir)
    }

    pub fn check_capture(&self, session_id: &str) -> Result<()> {
        let dir = self.active_dir(session_id)?;
        if evidence_paths(&dir.join(".draft"))?.len() >= MAX_EVIDENCE {
            return Err("Maximum of 8 images per finding".into());
        }
        Ok(())
    }

    pub fn append_evidence(&self, session_id: &str, bytes: &[u8]) -> Result<Workspace> {
        let dir = self.active_dir(session_id)?;
        let draft = dir.join(".draft");
        let count = evidence_paths(&draft)?.len();
        if count >= MAX_EVIDENCE {
            return Err("Maximum of 8 images per finding".into());
        }
        validate_png(bytes)?;
        ensure_dir(&draft)?;
        write_png(&draft.join(evidence_name(count + 1)), bytes)?;
        self.snapshot()
    }

    pub fn save_finding(&self, session_id: &str, input: FindingInput) -> Result<Workspace> {
        let dir = self.active_dir(session_id)?;
        let input = clean_input(input)?;
        let draft = dir.join(".draft");
        let files = evidence_paths(&draft)?;
        if files.is_empty() {
            return Err("Capture at least one image before saving".into());
        }
        let findings = dir.join("findings");
        ensure_dir(&findings)?;
        let next = read_findings(&findings)?
            .iter()
            .filter_map(|f| valid_finding_id(&f.id))
            .max()
            .unwrap_or(0)
            + 1;
        if next > MAX_FINDINGS {
            return Err("Finding limit reached".into());
        }
        let mut evidence = Vec::new();
        for (i, path) in files.iter().enumerate() {
            let mut bytes = Vec::new();
            File::open(path)
                .map_err(fail("Cannot open evidence"))?
                .take(MAX_PNG as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(fail("Cannot read evidence"))?;
            let (width, height) = validate_png(&bytes)?;
            evidence.push(Evidence {
                file: evidence_name(i + 1),
                width,
                height,
            });
        }
        let finding = Finding {
            schema_version: SCHEMA,
            id: finding_name(next),
            session_id: session_id.to_owned(),
            created_at_unix: now()?,
            input,
            evidence,
        };
        atomic_json(&draft.join("finding.json"), &finding)?;
        let destination = findings.join(&finding.id);
        if fs::symlink_metadata(&destination).is_ok() {
            return Err("Finding ID collision".into());
        }
        fs::rename(&draft, &destination).map_err(fail("Cannot publish finding; draft retained"))?;
        // Publication is the commit point. An fsync error requires a reload, not a blind retry.
        sync_dir(&findings)?;
        sync_dir(&dir)?;
        self.snapshot()
    }

    pub fn update_finding(
        &self,
        session_id: &str,
        finding_id: &str,
        input: FindingInput,
    ) -> Result<Workspace> {
        let dir = self.active_dir(session_id)?;
        valid_finding_id(finding_id).ok_or("Invalid finding ID")?;
        let input = clean_input(input)?;
        let findings_dir = dir.join("findings");
        let finding_dir = findings_dir.join(finding_id);
        checked_dir(&finding_dir)?;
        let json_path = finding_dir.join("finding.json");
        let mut existing: Finding = read_json(&json_path)?;
        if existing.schema_version != SCHEMA || existing.id != finding_id {
            return Err("Invalid finding metadata; no data was reset".into());
        }
        existing.input = input;
        atomic_json(&json_path, &existing)?;
        self.snapshot()
    }

    pub fn delete_finding(&self, session_id: &str, finding_id: &str) -> Result<Workspace> {
        let dir = self.active_dir(session_id)?;
        valid_finding_id(finding_id).ok_or("Invalid finding ID")?;
        let findings_dir = dir.join("findings");
        let finding_dir = findings_dir.join(finding_id);
        checked_dir(&finding_dir)?;
        // Staged rename before removal: a crash after rename leaves a .deleted-* orphan
        // that cleanup_orphans will remove on the next startup.
        let staged = findings_dir.join(format!(".deleted-{}", id()));
        fs::rename(&finding_dir, &staged).map_err(fail("Cannot stage finding for deletion"))?;
        sync_dir(&findings_dir)?;
        fs::remove_dir_all(&staged)
            .map_err(fail("Finding removed from session but cleanup failed"))?;
        sync_dir(&findings_dir)?;
        self.snapshot()
    }

    pub fn discard_draft(&self, session_id: &str) -> Result<Workspace> {
        let dir = self.active_dir(session_id)?;
        let draft = dir.join(".draft");
        if optional_dir(&draft)? {
            let discarded = dir.join(format!(".discarded-{}", id()));
            fs::rename(&draft, &discarded).map_err(fail("Cannot discard draft"))?;
            sync_dir(&dir)?;
            fs::remove_dir_all(&discarded)
                .map_err(fail("Draft removed from session but cleanup failed"))?;
            sync_dir(&dir)?;
        }
        self.snapshot()
    }
}

// Kept separate from window management so CI can exercise cancellation and provider failures.
pub fn capture_with(
    provider: &impl CaptureProvider,
    persist: impl FnOnce(&[u8]) -> Result<Workspace>,
) -> Result<Option<Workspace>> {
    match provider.capture()? {
        Some(bytes) => persist(&bytes).map(Some),
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::test_png;
    use std::os::unix::fs::PermissionsExt as _;
    struct Temp(PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn setup() -> (Temp, Store, String, PathBuf) {
        let root = std::env::temp_dir().join(format!("faultquill-findings-{}", id()));
        private_dir(&root).unwrap();
        let out = root.join("out");
        private_dir(&out).unwrap();
        let store = Store::open(root.join("state")).unwrap();
        let project = store
            .create_project("Raycode", &out)
            .unwrap()
            .projects
            .remove(0);
        let session = store
            .start_session(&project.id, "Review")
            .unwrap()
            .sessions
            .remove(0);
        let dir = out.join(project.id).join(&session.id);
        (Temp(root), store, session.id, dir)
    }
    fn input() -> FindingInput {
        FindingInput {
            description: "Broken button".into(),
            expected: "Aligned".into(),
            category: "visual".into(),
            severity: "medium".into(),
        }
    }
    #[test]
    fn multiple_evidence_and_sequential_findings() {
        let (_tmp, store, sid, dir) = setup();
        store.append_evidence(&sid, &test_png()).unwrap();
        assert_eq!(
            store
                .append_evidence(&sid, &test_png())
                .unwrap()
                .capture
                .unwrap()
                .draft_count,
            2
        );
        let state = store.save_finding(&sid, input()).unwrap().capture.unwrap();
        assert_eq!((state.draft_count, state.findings.len()), (0, 1));
        assert_eq!(state.findings[0].id, "FQ-001");
        assert_eq!(state.findings[0].evidence_count, 2);
        assert!(dir.join("findings/FQ-001/evidence-02.png").is_file());
        store.append_evidence(&sid, &test_png()).unwrap();
        store.save_finding(&sid, input()).unwrap();
        assert!(dir.join("findings/FQ-002/finding.json").is_file());
    }
    #[test]
    fn validation_preserves_draft_and_blocks_finalization() {
        let (_tmp, store, sid, _dir) = setup();
        assert!(store.append_evidence(&sid, b"bad").is_err());
        assert!(store.save_finding(&sid, input()).is_err());
        store.append_evidence(&sid, &test_png()).unwrap();
        let mut invalid = input();
        invalid.description.clear();
        assert!(store.save_finding(&sid, invalid).is_err());
        assert!(store.finalize_session(&sid).is_err());
        assert_eq!(store.snapshot().unwrap().capture.unwrap().draft_count, 1);
        store.discard_draft(&sid).unwrap();
        store.finalize_session(&sid).unwrap();
        assert!(store.append_evidence(&sid, &test_png()).is_err());
    }
    #[test]
    fn draft_survives_restart() {
        let (tmp, store, sid, _dir) = setup();
        store.append_evidence(&sid, &test_png()).unwrap();
        drop(store);
        let store = Store::open(tmp.0.join("state")).unwrap();
        assert_eq!(store.snapshot().unwrap().capture.unwrap().draft_count, 1);
        store.save_finding(&sid, input()).unwrap();
    }
    #[test]
    fn capture_limit_and_stale_session() {
        let (_tmp, store, sid, _dir) = setup();
        assert!(store.check_capture("../bad").is_err());
        for _ in 0..MAX_EVIDENCE {
            store.append_evidence(&sid, &test_png()).unwrap();
        }
        assert!(store.check_capture(&sid).is_err());
        assert!(store.append_evidence(&sid, &test_png()).is_err());
    }
    #[test]
    fn provider_cancel_and_error_do_not_write() {
        struct Fake(bool);
        impl CaptureProvider for Fake {
            fn capture(&self) -> Result<Option<Vec<u8>>> {
                if self.0 {
                    Err("failed".into())
                } else {
                    Ok(None)
                }
            }
        }
        let (_tmp, store, sid, dir) = setup();
        assert!(
            capture_with(&Fake(false), |bytes| store.append_evidence(&sid, bytes))
                .unwrap()
                .is_none()
        );
        assert!(capture_with(&Fake(true), |bytes| store.append_evidence(&sid, bytes)).is_err());
        assert!(!dir.join(".draft").exists());
        assert_eq!(store.snapshot().unwrap().capture.unwrap().findings.len(), 0);
    }
    #[test]
    fn failed_save_keeps_captured_evidence() {
        let (_tmp, store, sid, dir) = setup();
        store.append_evidence(&sid, &test_png()).unwrap();
        // Block publication with an unexpected file at the findings directory.
        fs::write(dir.join("findings"), b"not a directory").unwrap();
        assert!(store.save_finding(&sid, input()).is_err());
        fs::remove_file(dir.join("findings")).unwrap();
        assert_eq!(store.snapshot().unwrap().capture.unwrap().draft_count, 1);
        store.save_finding(&sid, input()).unwrap();
    }
    #[test]
    fn evidence_symlink_is_refused() {
        let (_tmp, store, sid, dir) = setup();
        store.append_evidence(&sid, &test_png()).unwrap();
        fs::remove_file(dir.join(".draft/evidence-01.png")).unwrap();
        std::os::unix::fs::symlink("/etc/passwd", dir.join(".draft/evidence-01.png")).unwrap();
        assert!(store.snapshot().is_err());
    }
    #[test]
    fn committed_findings_readable_after_restart() {
        let (tmp, store, sid, dir) = setup();
        store.append_evidence(&sid, &test_png()).unwrap();
        store.save_finding(&sid, input()).unwrap();
        drop(store);
        let store = Store::open(tmp.0.join("state")).unwrap();
        let state = store.snapshot().unwrap().capture.unwrap();
        assert_eq!(state.findings.len(), 1);
        assert_eq!(state.findings[0].id, "FQ-001");
        assert_eq!(state.findings[0].input.description, "Broken button");
        assert!(dir.join("findings/FQ-001/finding.json").is_file());
        assert!(dir.join("findings/FQ-001/evidence-01.png").is_file());
    }
    #[test]
    fn update_finding_replaces_input_atomically() {
        let (_tmp, store, sid, dir) = setup();
        store.append_evidence(&sid, &test_png()).unwrap();
        store.save_finding(&sid, input()).unwrap();
        let updated = FindingInput {
            description: "Updated description".into(),
            expected: "Should work".into(),
            category: "functional".into(),
            severity: "high".into(),
        };
        let state = store
            .update_finding(&sid, "FQ-001", updated.clone())
            .unwrap()
            .capture
            .unwrap();
        assert_eq!(state.findings[0].input.description, "Updated description");
        assert_eq!(state.findings[0].input.severity, "high");
        // File is updated, not replaced with a new one.
        assert!(dir.join("findings/FQ-001/finding.json").is_file());
        assert!(dir.join("findings/FQ-001/evidence-01.png").is_file());
        assert_eq!(
            fs::metadata(dir.join("findings/FQ-001/finding.json"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
    }
    #[test]
    fn update_finding_validates_input_and_id() {
        let (_tmp, store, sid, _dir) = setup();
        store.append_evidence(&sid, &test_png()).unwrap();
        store.save_finding(&sid, input()).unwrap();
        assert!(store
            .update_finding(&sid, "FQ-000", input())
            .is_err());
        assert!(store
            .update_finding(&sid, "FQ-9999999", input())
            .is_err());
        assert!(store
            .update_finding(&sid, "FQ-002", input())
            .is_err());
        let mut bad = input();
        bad.description.clear();
        assert!(store.update_finding(&sid, "FQ-001", bad).is_err());
        // Original unchanged.
        assert_eq!(
            store
                .snapshot()
                .unwrap()
                .capture
                .unwrap()
                .findings[0]
                .input
                .description,
            "Broken button"
        );
    }
    #[test]
    fn delete_finding_removes_dir_and_renumbers_next_save() {
        let (_tmp, store, sid, dir) = setup();
        store.append_evidence(&sid, &test_png()).unwrap();
        store.save_finding(&sid, input()).unwrap();
        store.append_evidence(&sid, &test_png()).unwrap();
        store.save_finding(&sid, input()).unwrap();
        assert_eq!(
            store.snapshot().unwrap().capture.unwrap().findings.len(),
            2
        );
        let state = store
            .delete_finding(&sid, "FQ-001")
            .unwrap()
            .capture
            .unwrap();
        assert_eq!(state.findings.len(), 1);
        assert_eq!(state.findings[0].id, "FQ-002");
        assert!(!dir.join("findings/FQ-001").exists());
        assert!(dir.join("findings/FQ-002/finding.json").is_file());
        // Next finding gets next sequential ID after the highest remaining.
        store.append_evidence(&sid, &test_png()).unwrap();
        let state = store.save_finding(&sid, input()).unwrap().capture.unwrap();
        assert_eq!(state.findings.len(), 2);
        assert_eq!(state.findings[1].id, "FQ-003");
    }
    #[test]
    fn delete_finding_refuses_invalid_ids() {
        let (_tmp, store, sid, _dir) = setup();
        store.append_evidence(&sid, &test_png()).unwrap();
        store.save_finding(&sid, input()).unwrap();
        assert!(store.delete_finding(&sid, "FQ-000").is_err());
        assert!(store.delete_finding(&sid, "FQ-002").is_err());
        assert!(store.delete_finding(&sid, "../escape").is_err());
    }
    #[test]
    fn orphaned_tmp_files_in_draft_are_cleaned_on_snapshot() {
        let (_tmp, store, sid, dir) = setup();
        store.append_evidence(&sid, &test_png()).unwrap();
        // Simulate a crash that left a .tmp- file in .draft.
        let draft = dir.join(".draft");
        let stale = draft.join(format!(".tmp-{}", id()));
        fs::write(&stale, b"partial").unwrap();
        assert!(stale.exists());
        // snapshot() triggers state_for_dir which runs cleanup_tmp_files.
        store.snapshot().unwrap();
        assert!(!stale.exists());
        // The real evidence is untouched.
        assert_eq!(store.snapshot().unwrap().capture.unwrap().draft_count, 1);
    }
    #[test]
    fn malformed_finding_metadata_is_not_silently_reset() {
        let (_tmp, store, sid, dir) = setup();
        store.append_evidence(&sid, &test_png()).unwrap();
        store.save_finding(&sid, input()).unwrap();
        let json_path = dir.join("findings/FQ-001/finding.json");
        fs::write(&json_path, b"not json").unwrap();
        assert!(store.snapshot().is_err());
        assert_eq!(fs::read(&json_path).unwrap(), b"not json");
    }
    #[test]
    fn finding_permissions_are_private() {
        let (_tmp, store, sid, dir) = setup();
        store.append_evidence(&sid, &test_png()).unwrap();
        store.save_finding(&sid, input()).unwrap();
        let mode = |p: &std::path::Path| {
            fs::metadata(p).unwrap().permissions().mode() & 0o777
        };
        assert_eq!(mode(&dir.join("findings")), 0o700);
        assert_eq!(mode(&dir.join("findings/FQ-001")), 0o700);
        assert_eq!(mode(&dir.join("findings/FQ-001/finding.json")), 0o600);
        assert_eq!(mode(&dir.join("findings/FQ-001/evidence-01.png")), 0o600);
    }
}
