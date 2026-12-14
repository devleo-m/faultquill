#[path = "reports.rs"]
pub mod reports;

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
    pub draft_id: Option<String>,
    pub draft_count: usize,
    pub findings_count: usize,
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
        if name == "finding.json"
            || name == "draft.json"
            || name.strip_prefix(".tmp-").is_some_and(valid_id)
        {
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

fn committed_indices(dir: &Path) -> Result<Vec<u32>> {
    if !optional_dir(dir)? {
        return Ok(vec![]);
    }
    let mut indices = vec![];
    for entry in fs::read_dir(dir).map_err(fail("Cannot list findings"))? {
        let entry = entry.map_err(fail("Cannot inspect finding"))?;
        let name = entry.file_name();
        let name = name.to_str().ok_or("Invalid finding directory name")?;
        if name.strip_prefix(".deleted-").is_some_and(valid_id) {
            checked_dir(&entry.path())?;
            continue;
        }
        let index = name
            .strip_prefix("FQ-")
            .and_then(|v| v.parse::<u32>().ok())
            .filter(|n| *n > 0 && *n <= MAX_FINDINGS && finding_name(*n) == name)
            .ok_or("Unexpected finding directory")?;
        checked_dir(&entry.path())?;
        let metadata = fs::symlink_metadata(entry.path().join("finding.json"))
            .map_err(fail("Finding metadata unavailable"))?;
        if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > MAX_METADATA
        {
            return Err("Unsafe finding metadata".into());
        }
        indices.push(index);
    }
    indices.sort_unstable();
    Ok(indices)
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DraftText {
    schema_version: u32,
    id: String,
    session_id: String,
    input: FindingInput,
}

fn empty_input() -> FindingInput {
    FindingInput {
        description: String::new(),
        expected: String::new(),
        category: String::new(),
        severity: String::new(),
    }
}

fn optional_metadata<T: serde::de::DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    match fs::symlink_metadata(path) {
        Ok(_) => read_json(path).map(Some),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(fail("Cannot inspect draft metadata")(e)),
    }
}

fn validate_draft_input(input: &FindingInput) -> Result<()> {
    if !["", "visual", "functional", "usability", "other"].contains(&input.category.as_str())
        || !["", "low", "medium", "high", "critical"].contains(&input.severity.as_str())
    {
        return Err("Invalid draft classification".into());
    }
    for text in [&input.description, &input.expected] {
        if text.len() > 16 * 1024
            || text
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
        {
            return Err("Draft fields must contain valid text of at most 16 KiB".into());
        }
    }
    Ok(())
}

fn draft_text(dir: &Path, sid: &str) -> Result<Option<DraftText>> {
    let draft = optional_metadata::<DraftText>(&dir.join("draft.json"))?;
    if let Some(d) = &draft {
        if d.schema_version != SCHEMA || !valid_id(&d.id) || d.session_id != sid {
            return Err("Invalid draft identity".into());
        }
        validate_draft_input(&d.input)?;
    }
    Ok(draft)
}

fn ensure_draft_text(dir: &Path, sid: &str) -> Result<DraftText> {
    if let Some(draft) = draft_text(dir, sid)? {
        return Ok(draft);
    }
    // Migration from FQ-005 or an interrupted save. The original metadata remains intact.
    let input = match optional_metadata::<Finding>(&dir.join("finding.json"))? {
        Some(f) => {
            if f.schema_version != SCHEMA || f.session_id != sid {
                return Err("Invalid legacy draft identity".into());
            }
            validate_draft_input(&f.input)?;
            f.input
        }
        None => empty_input(),
    };
    let draft = DraftText {
        schema_version: SCHEMA,
        id: id(),
        session_id: sid.to_owned(),
        input,
    };
    atomic_json(&dir.join("draft.json"), &draft)?;
    Ok(draft)
}

fn read_png(path: &Path) -> Result<(u32, u32)> {
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(fail("Cannot open evidence"))?
        .take(MAX_PNG as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(fail("Cannot read evidence"))?;
    validate_png(&bytes)
}

fn validate_committed(dir: &Path, sid: &str, deep: bool) -> Result<Vec<CommittedFinding>> {
    let indices = committed_indices(dir)?;
    let mut result = Vec::new();
    for index in &indices {
        let name = finding_name(*index);
        let path = dir.join(&name);
        let f: Finding = read_json(&path.join("finding.json"))?;
        let files = evidence_paths(&path)?;
        if f.schema_version != SCHEMA
            || f.id != name
            || f.session_id != sid
            || f.created_at_unix > MAX_TIMESTAMP
            || f.evidence.is_empty()
            || f.evidence.len() != files.len()
            || clean_input(f.input.clone())? != f.input
        {
            return Err("Invalid committed finding metadata; no data was reset".into());
        }
        if optional_metadata::<DraftText>(&path.join("draft.json"))?.is_some() {
            return Err("Unexpected draft text in committed finding".into());
        }
        for (i, evidence) in f.evidence.iter().enumerate() {
            if evidence.file != evidence_name(i + 1)
                || evidence.width == 0
                || evidence.height == 0
                || u64::from(evidence.width) * u64::from(evidence.height) > 40_000_000
            {
                return Err("Invalid committed evidence metadata".into());
            }
            if deep && read_png(&files[i])? != (evidence.width, evidence.height) {
                return Err("Committed evidence dimensions do not match metadata".into());
            }
        }
        result.push(CommittedFinding {
            id: f.id,
            input: f.input,
            evidence_count: f.evidence.len(),
            created_at_unix: f.created_at_unix,
        });
    }
    Ok(result)
}

pub(super) fn state_for_dir(dir: &Path, sid: &str) -> Result<CaptureState> {
    checked_dir(dir)?;
    let draft = dir.join(".draft");
    let files = evidence_paths(&draft)?;
    let d = if files.is_empty() {
        None
    } else {
        Some(ensure_draft_text(&draft, sid)?)
    };
    let findings = validate_committed(&dir.join("findings"), sid, false)?;
    // A missing legacy counter is initialized during recovery or before mutation.
    let _ = sequence(dir, sid)?;
    Ok(CaptureState {
        draft_count: files.len(),
        findings_count: findings.len(),
        findings,
        draft_id: d.as_ref().map(|d| d.id.clone()),
        draft_input: d.map(|d| d.input),
    })
}

// Persist the high-water mark before publication or deletion. Gaps are fine;
// a crash cannot make a reserved ID available again on a supported filesystem.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sequence {
    schema_version: u32,
    session_id: String,
    last_reserved: u32,
}

fn parse_finding_id(name: &str) -> Option<u32> {
    name.strip_prefix("FQ-")
        .and_then(|v| v.parse::<u32>().ok())
        .filter(|n| *n > 0 && *n <= MAX_FINDINGS && finding_name(*n) == name)
}

fn sequence(dir: &Path, sid: &str) -> Result<Sequence> {
    let highest = committed_indices(&dir.join("findings"))?
        .last()
        .copied()
        .unwrap_or(0);
    match optional_metadata::<Sequence>(&dir.join("finding-sequence.json"))? {
        Some(seq)
            if seq.schema_version == SCHEMA
                && seq.session_id == sid
                && seq.last_reserved >= highest
                && seq.last_reserved <= MAX_FINDINGS =>
        {
            Ok(seq)
        }
        Some(_) => Err("Invalid finding sequence; manual recovery required".into()),
        None => Ok(Sequence {
            schema_version: SCHEMA,
            session_id: sid.to_owned(),
            last_reserved: highest,
        }),
    }
}
fn persist_sequence(dir: &Path, seq: &Sequence) -> Result<()> {
    atomic_json(&dir.join("finding-sequence.json"), seq)
}

// Preserve ambiguous artifacts on the same filesystem. Never recursively delete
// an unrecognized directory or treat a symlink as an owned temporary file.
pub(super) fn quarantine(
    dir: &Path,
    owner: &Path,
    prefix: &str,
    notes: &mut Vec<String>,
) -> Result<()> {
    if !optional_dir(dir)? {
        return Ok(());
    }
    for entry in fs::read_dir(dir).map_err(fail("Cannot scan recovery artifacts"))? {
        let entry = entry.map_err(fail("Cannot inspect recovery artifact"))?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let Some(suffix) = name.strip_prefix(prefix) else {
            continue;
        };
        if !valid_id(suffix) {
            continue;
        }
        let m =
            fs::symlink_metadata(entry.path()).map_err(fail("Cannot inspect recovery artifact"))?;
        if m.file_type().is_symlink() || !(m.is_file() || m.is_dir()) {
            return Err("Unsafe recovery artifact; inspect manually".into());
        }
        let recovery = owner.join(".recovery");
        ensure_dir(&recovery)?;
        let target = recovery.join(format!("{}-{}", id(), name));
        fs::rename(entry.path(), &target).map_err(fail("Cannot quarantine recovery artifact"))?;
        sync_dir(&recovery)?;
        sync_dir(dir)?;
        notes.push(format!(
            "Preserved interrupted artifact in .recovery: {name}"
        ));
    }
    Ok(())
}

pub(super) fn recover_session(
    dir: &Path,
    session: &Session,
    notes: &mut Vec<String>,
) -> Result<()> {
    quarantine(dir, dir, ".tmp-", notes)?;
    // Explicitly discarded items are hidden; preserve interrupted tombstones for
    // manual review rather than guessing whether a crash completed the discard.
    quarantine(dir, dir, ".discarded-", notes)?;
    let draft = dir.join(".draft");
    quarantine(&draft, dir, ".tmp-", notes)?;
    let files = evidence_paths(&draft)?;
    if !files.is_empty() {
        if session.status != SessionStatus::Active {
            return Err("Finalized session contains a pending draft".into());
        }
        for path in &files {
            read_png(path)?;
        }
        ensure_draft_text(&draft, &session.id)?;
    } else if optional_dir(&draft)? {
        // Empty draft may contain a text sidecar from an interrupted write.
        let recovery = dir.join(".recovery");
        ensure_dir(&recovery)?;
        fs::rename(&draft, recovery.join(format!("{}-empty-draft", id())))
            .map_err(fail("Cannot preserve empty draft"))?;
        sync_dir(&recovery)?;
        sync_dir(dir)?;
        notes.push("Preserved empty interrupted draft in .recovery".into());
    }
    let findings = dir.join("findings");
    // Old versions could leave deletion tombstones under findings/. Recover the
    // highest known ID from their metadata before moving them out of the live list.
    let mut deleted_high = 0;
    if optional_dir(&findings)? {
        for entry in fs::read_dir(&findings).map_err(fail("Cannot scan deletion artifacts"))? {
            let entry = entry.map_err(fail("Cannot inspect deletion artifact"))?;
            let name = entry.file_name();
            if !name
                .to_str()
                .and_then(|n| n.strip_prefix(".deleted-"))
                .is_some_and(valid_id)
            {
                continue;
            }
            checked_dir(&entry.path())?;
            let f: Finding = read_json(&entry.path().join("finding.json"))?;
            if f.schema_version != SCHEMA || f.session_id != session.id {
                return Err("Invalid deletion artifact; inspect manually".into());
            }
            deleted_high =
                deleted_high.max(parse_finding_id(&f.id).ok_or("Invalid deleted finding ID")?);
        }
    }
    // Read live IDs ignoring only recognized tombstones, but retain them until
    // the high-water mark is durably persisted.
    let live_high = committed_indices(&findings)?.last().copied().unwrap_or(0);
    let mut seq = sequence(dir, &session.id)?;
    seq.last_reserved = seq.last_reserved.max(live_high).max(deleted_high);
    if deleted_high > 0
        || (session.status == SessionStatus::Active
            && optional_metadata::<Sequence>(&dir.join("finding-sequence.json"))?.is_none())
    {
        persist_sequence(dir, &seq)?;
    }
    quarantine(&findings, dir, ".deleted-", notes)?;
    for index in committed_indices(&findings)? {
        quarantine(&findings.join(finding_name(index)), dir, ".tmp-", notes)?;
    }
    validate_committed(&findings, &session.id, true)?;
    Ok(())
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
        ensure_draft_text(&draft, session_id)?;
        write_png(&draft.join(evidence_name(count + 1)), bytes)?;
        self.snapshot()
    }

    pub fn save_draft_text(
        &self,
        session_id: &str,
        draft_id: &str,
        input: FindingInput,
    ) -> Result<()> {
        validate_draft_input(&input)?;
        let dir = self.active_dir(session_id)?.join(".draft");
        if evidence_paths(&dir)?.is_empty() {
            return Err("No pending draft".into());
        }
        let mut draft = ensure_draft_text(&dir, session_id)?;
        if draft.id != draft_id {
            return Err("Draft changed; reload workspace".into());
        }
        draft.input = input;
        atomic_json(&dir.join("draft.json"), &draft)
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
        let mut seq = sequence(&dir, session_id)?;
        let next = seq.last_reserved + 1;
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
        seq.last_reserved = next;
        persist_sequence(&dir, &seq)?;
        let finding = Finding {
            schema_version: SCHEMA,
            id: finding_name(next),
            session_id: session_id.to_owned(),
            created_at_unix: now()?,
            input,
            evidence,
        };
        atomic_json(&draft.join("finding.json"), &finding)?;
        // The complete finding.json is durable; it is the fallback if interrupted here.
        fs::remove_file(draft.join("draft.json"))
            .map_err(fail("Cannot complete draft metadata"))?;
        sync_dir(&draft)?;
        let destination = findings.join(&finding.id);
        if fs::symlink_metadata(&destination).is_ok() {
            return Err("Finding ID collision".into());
        }
        fs::rename(&draft, &destination).map_err(fail("Cannot publish finding; draft retained"))?;
        // Publication is the commit point. An fsync error requires a reload, not a blind retry.
        sync_dir(&findings)?;
        sync_dir(&dir)?;
        self.snapshot()
            .map(|ws| reports::after_change(ws, session_id))
    }

    pub fn update_finding(
        &self,
        session_id: &str,
        finding_id: &str,
        input: FindingInput,
    ) -> Result<Workspace> {
        let dir = self.active_dir(session_id)?;
        parse_finding_id(finding_id).ok_or("Invalid finding ID")?;
        if !evidence_paths(&dir.join(".draft"))?.is_empty() {
            return Err("Save or discard the pending draft first".into());
        }
        let findings = dir.join("findings");
        validate_committed(&findings, session_id, true)?;
        let finding_dir = findings.join(finding_id);
        checked_dir(&finding_dir)?;
        let path = finding_dir.join("finding.json");
        let mut f: Finding = read_json(&path)?;
        f.input = clean_input(input)?;
        atomic_json(&path, &f)?;
        self.snapshot()
            .map(|ws| reports::after_change(ws, session_id))
    }

    pub fn delete_finding(&self, session_id: &str, finding_id: &str) -> Result<Workspace> {
        let dir = self.active_dir(session_id)?;
        parse_finding_id(finding_id).ok_or("Invalid finding ID")?;
        if !evidence_paths(&dir.join(".draft"))?.is_empty() {
            return Err("Save or discard the pending draft first".into());
        }
        let findings = dir.join("findings");
        let finding_dir = findings.join(finding_id);
        checked_dir(&finding_dir)?;
        validate_committed(&findings, session_id, true)?;
        let seq = sequence(&dir, session_id)?;
        persist_sequence(&dir, &seq)?;
        let recovery = dir.join(".recovery");
        ensure_dir(&recovery)?;
        let target = recovery.join(format!("deleted-{finding_id}-{}", id()));
        fs::rename(&finding_dir, &target).map_err(fail("Cannot move finding to recovery"))?;
        sync_dir(&recovery)?;
        sync_dir(&findings)?;
        self.snapshot()
            .map(|ws| reports::after_change(ws, session_id))
    }

    pub fn discard_draft(&self, session_id: &str) -> Result<Workspace> {
        let dir = self.active_dir(session_id)?;
        let draft = dir.join(".draft");
        if optional_dir(&draft)? {
            let recovery = dir.join(".recovery");
            ensure_dir(&recovery)?;
            let discarded = recovery.join(format!("discarded-{}", id()));
            fs::rename(&draft, &discarded).map_err(fail("Cannot discard draft"))?;
            sync_dir(&recovery)?;
            sync_dir(&dir)?;
        }
        self.snapshot()
    }
}

// Kept separate from window management so CI can exercise cancellation and provider failures.
pub fn capture_with(
    provider: &impl CaptureProvider,
    persist: impl FnOnce(&[u8]) -> Result<Option<Workspace>>,
) -> Result<Option<Workspace>> {
    match provider.capture()? {
        Some(bytes) => persist(&bytes),
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::test_png;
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
        assert_eq!((state.draft_count, state.findings_count), (0, 1));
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
        assert!(capture_with(&Fake(false), |bytes| store
            .append_evidence(&sid, bytes)
            .map(Some))
        .unwrap()
        .is_none());
        assert!(capture_with(&Fake(true), |bytes| store
            .append_evidence(&sid, bytes)
            .map(Some))
        .is_err());
        assert!(!dir.join(".draft").exists());
        assert_eq!(store.snapshot().unwrap().capture.unwrap().findings_count, 0);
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
    fn autosave_restores_text_and_rejects_stale_identity() {
        let (tmp, store, sid, _) = setup();
        let state = store
            .append_evidence(&sid, &test_png())
            .unwrap()
            .capture
            .unwrap();
        let token = state.draft_id.unwrap();
        let mut text = input();
        text.description = "  unfinished \n".into();
        store.save_draft_text(&sid, &token, text.clone()).unwrap();
        drop(store);
        let store = Store::open(tmp.0.join("state")).unwrap();
        assert_eq!(
            store
                .recover_snapshot()
                .unwrap()
                .capture
                .unwrap()
                .draft_input,
            Some(text)
        );
        store.discard_draft(&sid).unwrap();
        store.append_evidence(&sid, &test_png()).unwrap();
        assert!(store.save_draft_text(&sid, &token, input()).is_err());
    }
    #[test]
    fn recovery_preserves_ambiguous_temp_and_rejects_corrupt_metadata() {
        let (_tmp, store, sid, dir) = setup();
        store.append_evidence(&sid, &test_png()).unwrap();
        let leftover = dir.join(".draft").join(format!(".tmp-{}", id()));
        fs::write(&leftover, b"unfinished").unwrap();
        let recovered = store.recover_snapshot().unwrap();
        assert!(!recovered.recovery_notes.is_empty());
        assert!(!leftover.exists());
        assert_eq!(fs::read_dir(dir.join(".recovery")).unwrap().count(), 1);
        store.save_finding(&sid, input()).unwrap();
    }
    #[test]
    fn recovery_detects_corrupt_png_in_finalized_session() {
        let (_tmp, store, sid, dir) = setup();
        store.append_evidence(&sid, &test_png()).unwrap();
        store.save_finding(&sid, input()).unwrap();
        store.finalize_session(&sid).unwrap();
        fs::write(dir.join("findings/FQ-001/evidence-01.png"), b"broken").unwrap();
        assert_eq!(store.recover_snapshot().unwrap().project_issues.len(), 1);
    }
    #[test]
    fn edits_and_deletes_keep_ids_monotonic_across_restart() {
        let (tmp, store, sid, dir) = setup();
        store.append_evidence(&sid, &test_png()).unwrap();
        store.save_finding(&sid, input()).unwrap();
        let mut changed = input();
        changed.description = "Updated".into();
        let state = store
            .update_finding(&sid, "FQ-001", changed.clone())
            .unwrap()
            .capture
            .unwrap();
        assert_eq!(state.findings[0].input, changed);
        assert!(store.update_finding(&sid, "../escape", input()).is_err());
        assert!(store.delete_finding(&sid, "FQ-999").is_err());
        store.delete_finding(&sid, "FQ-001").unwrap();
        assert!(!dir.join("findings/FQ-001").exists());
        drop(store);
        let store = Store::open(tmp.0.join("state")).unwrap();
        assert!(store.recover_snapshot().unwrap().project_issues.is_empty());
        store.append_evidence(&sid, &test_png()).unwrap();
        let state = store.save_finding(&sid, input()).unwrap().capture.unwrap();
        assert_eq!(state.findings[0].id, "FQ-002");
        assert!(dir.join("findings/FQ-002/evidence-01.png").is_file());
    }
    #[test]
    fn legacy_deletion_tombstone_is_preserved_and_id_reserved() {
        let (_tmp, store, sid, dir) = setup();
        store.append_evidence(&sid, &test_png()).unwrap();
        store.save_finding(&sid, input()).unwrap();
        fs::remove_file(dir.join("finding-sequence.json")).unwrap();
        let old = dir.join("findings").join(format!(".deleted-{}", id()));
        fs::rename(dir.join("findings/FQ-001"), &old).unwrap();
        let recovered = store.recover_snapshot().unwrap();
        assert!(recovered.project_issues.is_empty());
        assert!(!old.exists());
        assert_eq!(fs::read_dir(dir.join(".recovery")).unwrap().count(), 1);
        store.append_evidence(&sid, &test_png()).unwrap();
        assert_eq!(
            store
                .save_finding(&sid, input())
                .unwrap()
                .capture
                .unwrap()
                .findings[0]
                .id,
            "FQ-002"
        );
    }
    #[test]
    fn mismatched_evidence_metadata_blocks_recovery() {
        let (_tmp, store, sid, dir) = setup();
        store.append_evidence(&sid, &test_png()).unwrap();
        store.save_finding(&sid, input()).unwrap();
        let path = dir.join("findings/FQ-001/finding.json");
        let mut f: Finding = read_json(&path).unwrap();
        f.evidence[0].width = 3;
        atomic_json(&path, &f).unwrap();
        assert_eq!(store.recover_snapshot().unwrap().project_issues.len(), 1);
    }
    #[test]
    fn discard_draft_preserves_in_recovery() {
        let (_tmp, store, sid, dir) = setup();
        store.append_evidence(&sid, &test_png()).unwrap();
        store.discard_draft(&sid).unwrap();
        assert!(!dir.join(".draft").exists());
        let recovery = dir.join(".recovery");
        assert!(recovery.is_dir());
        let entries: Vec<_> = fs::read_dir(&recovery).unwrap().collect();
        assert_eq!(entries.len(), 1);
        let name = entries[0].as_ref().unwrap().file_name();
        assert!(
            name.to_str().unwrap().starts_with("discarded-"),
            "expected discarded-<uuid>, got {name:?}"
        );
        // The discarded directory contains the original evidence.
        assert!(entries[0]
            .as_ref()
            .unwrap()
            .path()
            .join("evidence-01.png")
            .is_file());
    }
    #[test]
    fn delete_finding_preserves_in_recovery() {
        let (_tmp, store, sid, dir) = setup();
        store.append_evidence(&sid, &test_png()).unwrap();
        store.save_finding(&sid, input()).unwrap();
        store.delete_finding(&sid, "FQ-001").unwrap();
        assert!(!dir.join("findings/FQ-001").exists());
        let recovery = dir.join(".recovery");
        assert!(recovery.is_dir());
        let entries: Vec<_> = fs::read_dir(&recovery).unwrap().collect();
        assert_eq!(entries.len(), 1);
        let name = entries[0].as_ref().unwrap().file_name();
        assert!(
            name.to_str().unwrap().starts_with("deleted-FQ-001-"),
            "expected deleted-FQ-001-<uuid>, got {name:?}"
        );
        // The recovery directory contains a valid finding.json with the original ID.
        let f: Finding =
            read_json(&entries[0].as_ref().unwrap().path().join("finding.json")).unwrap();
        assert_eq!(f.id, "FQ-001");
        assert_eq!(f.session_id, sid);
    }
}
