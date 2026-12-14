//! Derived Markdown reports and bounded, on-demand evidence previews.
use super::*;
use std::fmt::Write as _;
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};

const MAX_REPORT: usize = 16 * 1024 * 1024;
const PREVIEW_EDGE: u32 = 768;
const MAX_PREVIEW: usize = 4 * 1024 * 1024;

#[derive(Debug, Serialize)]
pub struct SessionReview {
    pub session: Session,
    pub project_name: String,
    pub findings: Vec<CommittedFinding>,
    pub draft_count: usize,
    pub draft_id: Option<String>,
    pub report_current: bool,
    pub report_warning: Option<String>,
}

// Escape all ASCII punctuation in single-line user labels. User paragraphs are
// placed in indented literal blocks, not interpreted as Markdown or HTML.
fn inline(value: &str) -> String {
    let mut out = String::new();
    for c in value.chars() {
        if c.is_ascii_punctuation() {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn literal(out: &mut String, text: &str) {
    for line in text.replace("\r\n", "\n").replace('\r', "\n").split('\n') {
        let _ = writeln!(out, "    {line}");
    }
    out.push('\n');
}

fn render(project: &Project, session: &Session, findings: &[CommittedFinding]) -> Result<String> {
    let mut out = String::new();
    let status = match session.status {
        SessionStatus::Active => "Active",
        SessionStatus::Finalized => "Finalized",
    };
    let _ = writeln!(out, "# QA Report — {}\n\n- Session: {}\n- Session ID: `{}`\n- Status: {status}\n- Created (Unix UTC seconds): {}\n- Session updated (Unix UTC seconds): {}\n- Findings: {}\n", inline(&project.name), inline(&session.title), session.id, session.created_at_unix, session.updated_at_unix, findings.len());
    out.push_str(
        "Only committed findings are included. Drafts and recovery copies are excluded.\n\n",
    );
    if findings.is_empty() {
        out.push_str("No findings recorded.\n");
    }
    for f in findings {
        let _ = writeln!(
            out,
            "## {}\n\n- Created (Unix UTC seconds): {}",
            f.id, f.created_at_unix
        );
        if !f.input.category.is_empty() {
            let _ = writeln!(out, "- Category: {}", inline(&f.input.category));
        }
        if !f.input.severity.is_empty() {
            let _ = writeln!(out, "- Severity: {}", inline(&f.input.severity));
        }
        out.push_str("\n### Description\n\n");
        literal(&mut out, &f.input.description);
        if !f.input.expected.is_empty() {
            out.push_str("### Expected behavior\n\n");
            literal(&mut out, &f.input.expected);
        }
        out.push_str("### Evidence\n\n");
        for i in 1..=f.evidence_count {
            let file = evidence_name(i);
            let _ = writeln!(
                out,
                "![{} evidence {i}](./findings/{}/{file})\n",
                f.id, f.id
            );
        }
        if out.len() > MAX_REPORT {
            return Err("Report exceeds 16 MiB; canonical findings are preserved".into());
        }
    }
    Ok(out)
}

fn report_matches(dir: &Path, expected: &[u8]) -> Result<bool> {
    let path = dir.join("REPORT.md");
    match fs::symlink_metadata(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(fail("Cannot inspect report")(e)),
        Ok(m) => {
            if !m.is_file() || m.file_type().is_symlink() {
                return Err("Unsafe report destination; original data preserved".into());
            }
            if m.len() != expected.len() as u64 || m.permissions().mode() & 0o777 != 0o600 {
                return Ok(false);
            }
            let mut buf = Vec::new();
            File::open(&path)
                .map_err(fail("Cannot open report"))?
                .take(MAX_REPORT as u64 + 1)
                .read_to_end(&mut buf)
                .map_err(fail("Cannot read report"))?;
            Ok(buf == expected)
        }
    }
}

fn publish(dir: &Path, report: &str) -> Result<()> {
    checked_dir(dir)?;
    if report_matches(dir, report.as_bytes())? {
        return Ok(());
    }
    let stage = dir.join(format!(".tmp-{}", id()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&stage)
        .map_err(fail("Cannot stage report"))?;
    // A failed stage is retained for the existing recovery/quarantine protocol.
    file.write_all(report.as_bytes())
        .map_err(fail("Cannot write report"))?;
    file.sync_all().map_err(fail("Cannot sync report"))?;
    drop(file);
    fs::rename(&stage, dir.join("REPORT.md")).map_err(fail("Cannot publish report"))?;
    sync_dir(dir)
}

fn directory(project: &Project, session: &Session) -> Result<PathBuf> {
    let dir = project_dir(project)?.join(&session.id);
    checked_dir(&dir)?;
    Ok(dir)
}

impl Store {
    // Locate a registered session without accepting filesystem paths or mutating
    // recovery state. Healthy projects remain readable in degraded mode.
    fn review_location(&self, pid: &str, sid: &str) -> Result<(Project, Session, PathBuf)> {
        if !valid_id(pid) || !valid_id(sid) {
            return Err("Invalid project or session ID".into());
        }
        let p = self
            .registry()?
            .projects
            .into_iter()
            .find(|p| p.id == pid)
            .ok_or("Unknown project")?;
        let dir = project_dir(&p)?.join(sid);
        checked_dir(&dir)?;
        let s: Session = read_json(&dir.join("session.json"))?;
        if s.schema_version != SCHEMA
            || s.id != sid
            || s.project_id != pid
            || clean_label(&s.title)? != s.title
            || s.updated_at_unix < s.created_at_unix
            || s.updated_at_unix > MAX_TIMESTAMP
        {
            return Err("Invalid session metadata".into());
        }
        Ok((p, s, dir))
    }

    pub fn review_session(&self, pid: &str, sid: &str) -> Result<SessionReview> {
        let (p, s, dir) = self.review_location(pid, sid)?;
        let findings = validate_committed(&dir.join("findings"), sid, true)?;
        let report = render(&p, &s, &findings);
        let check = report.and_then(|r| report_matches(&dir, r.as_bytes()));
        let (report_current, report_warning) = match check {
            Ok(true) => (true, None),
            Ok(false) => (
                false,
                Some("Report missing or outdated; regenerate it".into()),
            ),
            Err(e) => (false, Some(e)),
        };
        let draft = dir.join(".draft");
        let files = evidence_paths(&draft)?;
        if s.status == SessionStatus::Finalized && !files.is_empty() {
            return Err("Finalized session has an unexpected draft".into());
        }
        let draft_id = if files.is_empty() {
            None
        } else {
            Some(
                draft_text(&draft, sid)?
                    .ok_or("Reload to recover draft identity")?
                    .id,
            )
        };
        Ok(SessionReview {
            session: s,
            project_name: p.name,
            findings,
            draft_count: files.len(),
            draft_id,
            report_current,
            report_warning,
        })
    }

    pub fn regenerate_report(&self, pid: &str, sid: &str) -> Result<SessionReview> {
        // Derived writes also respect the existing degraded-mode guard.
        self.snapshot()?;
        let (p, s, dir) = self.review_location(pid, sid)?;
        let findings = validate_committed(&dir.join("findings"), sid, true)?;
        publish(&dir, &render(&p, &s, &findings)?)?;
        self.review_session(pid, sid)
    }

    pub fn open_session_folder(&self, pid: &str, sid: &str) -> Result<()> {
        let (_, _, dir) = self.review_location(pid, sid)?;
        // A fixed command and a canonical absolute directory, never shell text.
        let mut child = Command::new("xdg-open")
            .arg(dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(fail("Cannot launch the desktop file manager"))?;
        let _ = std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }

    pub fn evidence_preview(
        &self,
        pid: &str,
        sid: &str,
        finding_id: Option<&str>,
        draft_id: Option<&str>,
        index: usize,
    ) -> Result<Vec<u8>> {
        if !(1..=MAX_EVIDENCE).contains(&index) {
            return Err("Invalid evidence index".into());
        }
        let (_, s, dir) = self.review_location(pid, sid)?;
        let (evidence_dir, expected_dimensions) = match (finding_id, draft_id) {
            (Some(fid), None) => {
                parse_finding_id(fid).ok_or("Invalid finding ID")?;
                let findings = dir.join("findings");
                // Validate canonical metadata and evidence names before resolving.
                let all = validate_committed(&findings, sid, false)?;
                if !all.iter().any(|f| f.id == fid && index <= f.evidence_count) {
                    return Err("Unknown finding evidence".into());
                }
                let path = findings.join(fid);
                let f: Finding = read_json(&path.join("finding.json"))?;
                let e = f
                    .evidence
                    .get(index - 1)
                    .ok_or("Unknown evidence metadata")?;
                (path, Some((e.width, e.height)))
            }
            (None, Some(token)) if s.status == SessionStatus::Active && valid_id(token) => {
                let draft = dir.join(".draft");
                checked_dir(&draft)?;
                if !draft_text(&draft, sid)?.is_some_and(|d| d.id == token) {
                    return Err("Draft changed; reload preview".into());
                }
                (draft, None)
            }
            _ => return Err("Choose exactly one finding or active draft".into()),
        };
        let paths = evidence_paths(&evidence_dir)?;
        let path = paths.get(index - 1).ok_or("Unknown evidence index")?;
        thumbnail(path, expected_dimensions)
    }
}

fn refresh_one(ws: &mut Workspace, sid: &str) {
    // Report errors are never reported as a failed canonical mutation. The report
    // is derived; the next recovery or explicit regenerate can rebuild it.
    let result = (|| -> Result<()> {
        let s = ws
            .sessions
            .iter()
            .find(|s| s.id == sid)
            .ok_or("Unknown session")?;
        let p = ws
            .projects
            .iter()
            .find(|p| p.id == s.project_id)
            .ok_or("Unknown project")?;
        let dir = directory(p, s)?;
        let findings = validate_committed(&dir.join("findings"), sid, false)?;
        publish(&dir, &render(p, s, &findings)?)
    })();
    if let Err(e) = result {
        ws.recovery_notes.push(format!(
            "Report for session {sid} is stale or unverified: {e}. Findings are preserved."
        ));
    }
}

pub(in crate::workspace) fn after_change(mut ws: Workspace, sid: &str) -> Workspace {
    refresh_one(&mut ws, sid);
    ws
}

pub(in crate::workspace) fn after_recovery(mut ws: Workspace) -> Workspace {
    if ws.project_issues.is_empty() {
        let ids: Vec<String> = ws.sessions.iter().map(|s| s.id.clone()).collect();
        for sid in ids {
            refresh_one(&mut ws, &sid);
        }
    }
    ws
}

fn thumbnail(path: &Path, expected_dimensions: Option<(u32, u32)>) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(fail("Cannot open evidence"))?
        .take(MAX_PNG as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(fail("Cannot read evidence"))?;
    // Decode the preview once, with the same input size, PNG and pixel bounds.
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
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|_| "Cannot decode preview")?;
    let (width, height) = (reader.info().width, reader.info().height);
    if width == 0
        || height == 0
        || u64::from(width) * u64::from(height) > crate::capture::MAX_PIXELS
        || reader.info().animation_control.is_some()
    {
        return Err("Unsupported PNG dimensions or animation".into());
    }
    if expected_dimensions.is_some_and(|expected| expected != (width, height)) {
        return Err("Evidence dimensions differ from metadata".into());
    }
    let len = reader.output_buffer_size();
    if len > 160 * 1024 * 1024 {
        return Err("Preview exceeds decode limit".into());
    }
    let mut pixels = vec![0; len];
    let frame = reader
        .next_frame(&mut pixels)
        .map_err(|_| "Cannot decode preview")?;
    reader.finish().map_err(|_| "Invalid PNG ending")?;
    let channels: usize = match frame.color_type {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Indexed => return Err("Unsupported preview color".into()),
    };
    if frame.bit_depth != png::BitDepth::Eight {
        return Err("Unsupported preview bit depth".into());
    }
    let (w, h) = (frame.width, frame.height);
    let edge = w.max(h).max(PREVIEW_EDGE);
    let tw = (u64::from(w) * u64::from(PREVIEW_EDGE) / u64::from(edge)).max(1) as u32;
    let th = (u64::from(h) * u64::from(PREVIEW_EDGE) / u64::from(edge)).max(1) as u32;
    let mut rgba = Vec::with_capacity(tw as usize * th as usize * 4);
    for y in 0..th {
        for x in 0..tw {
            let sy = (u64::from(y) * u64::from(h) / u64::from(th)) as usize;
            let sx = (u64::from(x) * u64::from(w) / u64::from(tw)) as usize;
            let i = sy * frame.line_size + sx * channels;
            let p = pixels
                .get(i..i + channels)
                .ok_or("Invalid preview pixel buffer")?;
            match channels {
                1 => rgba.extend([p[0], p[0], p[0], 255]),
                2 => rgba.extend([p[0], p[0], p[0], p[1]]),
                3 => rgba.extend([p[0], p[1], p[2], 255]),
                _ => rgba.extend_from_slice(p),
            }
        }
    }
    let mut result = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut result, tw, th);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|_| "Cannot encode preview")?;
        writer
            .write_image_data(&rgba)
            .map_err(|_| "Cannot encode preview pixels")?;
        writer.finish().map_err(|_| "Cannot finish preview")?;
    }
    if result.len() > MAX_PREVIEW {
        return Err("Preview exceeds IPC limit".into());
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::test_png;
    use std::os::unix::fs::symlink;
    struct Temp(PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn setup() -> (Temp, Store, String, String, PathBuf) {
        let root = std::env::temp_dir().join(format!("faultquill-report-test-{}", id()));
        private_dir(&root).unwrap();
        let out = root.join("out");
        private_dir(&out).unwrap();
        let store = Store::open(root.join("state")).unwrap();
        let pid = store
            .create_project("Demo <tag>", &out)
            .unwrap()
            .projects
            .remove(0)
            .id;
        let sid = store
            .start_session(&pid, "Review [test]")
            .unwrap()
            .sessions
            .remove(0)
            .id;
        let dir = out.join(&pid).join(&sid);
        (Temp(root), store, pid, sid, dir)
    }
    fn input(text: &str) -> FindingInput {
        FindingInput {
            description: text.into(),
            expected: String::new(),
            category: "visual".into(),
            severity: String::new(),
        }
    }
    #[test]
    fn report_updates_on_create_edit_delete_finalize_and_links_exist() {
        let (_tmp, store, pid, sid, dir) = setup();
        assert!(dir.join("REPORT.md").is_file());
        for _ in 0..2 {
            store.append_evidence(&sid, &test_png()).unwrap();
        }
        store
            .save_finding(&sid, input("Line 1\n# not a heading\n<script>bad</script>"))
            .unwrap();
        let report = fs::read_to_string(dir.join("REPORT.md")).unwrap();
        assert!(report.contains("    # not a heading\n    <script>bad</script>"));
        for line in report.lines().filter(|l| l.starts_with("![")) {
            let relative = line.split_once("](").unwrap().1.strip_suffix(')').unwrap();
            assert!(dir.join(relative).is_file());
        }
        assert_eq!(report.lines().filter(|l| l.starts_with("![")).count(), 2);
        store
            .update_finding(&sid, "FQ-001", input("Edited"))
            .unwrap();
        assert!(fs::read_to_string(dir.join("REPORT.md"))
            .unwrap()
            .contains("    Edited"));
        store.delete_finding(&sid, "FQ-001").unwrap();
        assert!(!fs::read_to_string(dir.join("REPORT.md"))
            .unwrap()
            .contains("## FQ-001"));
        store.finalize_session(&sid).unwrap();
        let review = store.review_session(&pid, &sid).unwrap();
        assert_eq!(review.session.status, SessionStatus::Finalized);
        assert!(review.report_current);
        assert!(fs::read_to_string(dir.join("REPORT.md"))
            .unwrap()
            .contains("Status: Finalized"));
        assert_eq!(
            fs::metadata(dir.join("REPORT.md"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
    }
    #[test]
    fn failed_report_does_not_undo_finding_and_recovery_regenerates() {
        let (_tmp, store, pid, sid, dir) = setup();
        fs::remove_file(dir.join("REPORT.md")).unwrap();
        private_dir(&dir.join("REPORT.md")).unwrap();
        store.append_evidence(&sid, &test_png()).unwrap();
        let ws = store.save_finding(&sid, input("Preserved")).unwrap();
        assert!(!ws.recovery_notes.is_empty());
        assert!(dir.join("findings/FQ-001/evidence-01.png").is_file());
        assert!(!store.review_session(&pid, &sid).unwrap().report_current);
        fs::remove_dir(dir.join("REPORT.md")).unwrap();
        store.recover_snapshot().unwrap();
        assert!(store.review_session(&pid, &sid).unwrap().report_current);
        let before = fs::read(dir.join("REPORT.md")).unwrap();
        store.regenerate_report(&pid, &sid).unwrap();
        assert_eq!(before, fs::read(dir.join("REPORT.md")).unwrap());
    }
    #[test]
    fn preview_checks_ids_draft_identity_and_refuses_symlink() {
        let (tmp, store, pid, sid, dir) = setup();
        store.append_evidence(&sid, &test_png()).unwrap();
        let review = store.review_session(&pid, &sid).unwrap();
        let token = review.draft_id.unwrap();
        assert!(store
            .evidence_preview(&pid, &sid, None, Some(&id()), 1)
            .is_err());
        let image = store
            .evidence_preview(&pid, &sid, None, Some(&token), 1)
            .unwrap();
        assert_eq!(validate_png(&image).unwrap(), (2, 1));
        store.save_finding(&sid, input("Example")).unwrap();
        assert!(store
            .evidence_preview(&pid, &sid, Some("../bad"), None, 1)
            .is_err());
        assert!(store
            .evidence_preview(&pid, &sid, Some("FQ-001"), None, 2)
            .is_err());
        assert!(store
            .evidence_preview(&pid, &sid, None, Some(&token), 1)
            .is_err());
        assert!(store
            .evidence_preview(&pid, &sid, Some("FQ-001"), None, 1)
            .is_ok());
        let path = dir.join("findings/FQ-001/evidence-01.png");
        fs::remove_file(&path).unwrap();
        symlink(tmp.0.join("unrelated"), &path).unwrap();
        assert!(store
            .evidence_preview(&pid, &sid, Some("FQ-001"), None, 1)
            .is_err());
    }
    #[test]
    fn larger_preview_is_bounded_and_preserves_original() {
        let (_tmp, store, pid, sid, dir) = setup();
        let mut png = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut png, 1000, 500);
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&vec![42; 1000 * 500 * 3]).unwrap();
            writer.finish().unwrap();
        }
        let state = store.append_evidence(&sid, &png).unwrap();
        let token = state.capture.unwrap().draft_id.unwrap();
        let preview = store
            .evidence_preview(&pid, &sid, None, Some(&token), 1)
            .unwrap();
        assert_eq!(validate_png(&preview).unwrap(), (768, 384));
        assert!(preview.len() <= MAX_PREVIEW);
        assert_eq!(fs::read(dir.join(".draft/evidence-01.png")).unwrap(), png);
    }
    #[test]
    fn discard_and_delete_preserve_actual_recovery_bytes() {
        let (_tmp, store, _pid, sid, dir) = setup();
        let png = test_png();
        store.append_evidence(&sid, &png).unwrap();
        store.discard_draft(&sid).unwrap();
        store.append_evidence(&sid, &png).unwrap();
        store.save_finding(&sid, input("Keep copy")).unwrap();
        store.delete_finding(&sid, "FQ-001").unwrap();
        let mut preserved = 0;
        for entry in fs::read_dir(dir.join(".recovery")).unwrap() {
            let path = entry.unwrap().path();
            if path.join("evidence-01.png").exists() {
                assert_eq!(fs::read(path.join("evidence-01.png")).unwrap(), png);
                preserved += 1;
            }
        }
        assert_eq!(preserved, 2);
    }
}
