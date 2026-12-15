//! Release-only CLI. Uses the existing QA crate and its locked dependencies.
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    env, fs, io,
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

struct Temp(PathBuf);
impl Temp {
    fn new() -> Result<Self> {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let p = env::temp_dir().join(format!("fq-release-{}-{stamp}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&p)?;
        Ok(Self(p))
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn output(cmd: &mut Command) -> Result<Vec<u8>> {
    let program = cmd.get_program().to_string_lossy().into_owned();
    let result = cmd.output()?;
    if !result.status.success() {
        return Err(format!(
            "{program} failed: {}",
            String::from_utf8_lossy(&result.stderr)
        )
        .into());
    }
    Ok(result.stdout)
}
fn text(cmd: &mut Command) -> Result<String> {
    Ok(String::from_utf8(output(cmd)?)?)
}
fn require(ok: bool, message: &str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(message.into())
    }
}
fn stable_version(v: &str) -> bool {
    let parts: Vec<_> = v.split('.').collect();
    parts.len() == 3
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.bytes().all(|b| b.is_ascii_digit())
                && (p.len() == 1 || !p.starts_with('0'))
        })
}
fn regular(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_file() && !m.file_type().is_symlink())
}
fn entries(dir: &Path) -> Result<Vec<fs::DirEntry>> {
    let mut out = fs::read_dir(dir)?.collect::<io::Result<Vec<_>>>()?;
    out.sort_by_key(|e| e.file_name());
    Ok(out)
}
fn files_under(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    require(
        fs::symlink_metadata(dir)?.is_dir(),
        "expected real package directory",
    )?;
    for e in entries(dir)? {
        let ty = e.file_type()?;
        if ty.is_dir() {
            files_under(&e.path(), out)?;
        } else if ty.is_file() {
            out.push(e.path());
        }
    }
    Ok(())
}
fn deb_field(deb: &Path, field: &str) -> Result<String> {
    Ok(
        text(Command::new("dpkg-deb").arg("-f").arg(deb).arg(field))?
            .trim()
            .to_owned(),
    )
}
fn has_dep(deps: &str, wanted: &str) -> bool {
    deps.split(',')
        .any(|dep| dep.trim().split([' ', '\t', '(']).next() == Some(wanted))
}
fn desktop_field<'a>(contents: &'a str, name: &str) -> Result<&'a str> {
    let mut in_entry = false;
    let mut found = None;
    for line in contents.lines().map(str::trim) {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key == name {
            require(found.is_none(), "duplicate desktop field")?;
            found = Some(value.trim());
        }
    }
    found.ok_or_else(|| format!("missing desktop field {name}").into())
}
fn valid_exec(exec: &str) -> bool {
    let mut words = exec.split_whitespace();
    let Some(binary) = words.next() else {
        return false;
    };
    let binary = binary
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(binary);
    matches!(binary, "faultquill" | "/usr/bin/faultquill")
        && match words.next() {
            None => true,
            Some(code) => matches!(code, "%f" | "%F" | "%u" | "%U") && words.next().is_none(),
        }
}
fn verify_deb(deb: &Path, version: Option<&str>) -> Result<()> {
    require(regular(deb), "package missing or not a regular file")?;
    print!("{}", text(Command::new("dpkg-deb").arg("--info").arg(deb))?);
    print!(
        "{}",
        text(Command::new("dpkg-deb").arg("--contents").arg(deb))?
    );
    require(
        deb_field(deb, "Package")? == "fault-quill",
        "wrong Debian package name",
    )?;
    require(
        deb_field(deb, "Architecture")? == "amd64",
        "expected amd64 package",
    )?;
    if let Some(v) = version {
        require(stable_version(v), "invalid stable version")?;
        require(
            deb_field(deb, "Version")? == v,
            "tag/package version mismatch",
        )?;
    }
    let deps = deb_field(deb, "Depends")?;
    require(
        !has_dep(&deps, "flameshot"),
        "obsolete capture application dependency",
    )?;
    for dep in [
        "xdg-utils",
        "libreoffice-writer",
        "libpipewire-0.3-0t64",
        "libxcb1",
        "libxcb-randr0",
        "libdbus-1-3",
        "libwayland-client0",
        "libegl1",
        "libgbm1",
    ] {
        require(has_dep(&deps, dep), &format!("missing dependency {dep}"))?;
    }
    let tmp = Temp::new()?;
    output(Command::new("dpkg-deb").arg("-x").arg(deb).arg(&tmp.0))?;
    let binary = tmp.0.join("usr/bin/faultquill");
    require(regular(&binary), "missing executable /usr/bin/faultquill")?;
    require(
        fs::metadata(&binary)?.permissions().mode() & 0o111 != 0,
        "binary not executable",
    )?;
    let mut desktop = Vec::new();
    files_under(&tmp.0.join("usr/share/applications"), &mut desktop)?;
    desktop.retain(|p| p.extension().is_some_and(|s| s == "desktop"));
    require(desktop.len() == 1, "expected one desktop entry")?;
    let contents = fs::read_to_string(&desktop[0])?;
    require(
        valid_exec(desktop_field(&contents, "Exec")?),
        "desktop Exec does not launch faultquill",
    )?;
    let icon = desktop_field(&contents, "Icon")?;
    require(
        !icon.is_empty()
            && icon
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)),
        "invalid desktop icon name",
    )?;
    let mut icons = Vec::new();
    files_under(&tmp.0.join("usr/share/icons"), &mut icons)?;
    let filename = format!("{icon}.png");
    require(
        icons
            .iter()
            .any(|p| p.file_name().is_some_and(|n| n == filename.as_str())),
        "missing referenced PNG icon",
    )?;
    println!("Debian package validation passed.");
    Ok(())
}
fn check_acceptance(record: &str, version: &str) -> Result<()> {
    require(stable_version(version), "invalid stable version")?;
    let field = |key: &str| -> Result<String> {
        let prefix = format!("{key}: ");
        let values: Vec<_> = record
            .lines()
            .filter_map(|s| s.strip_prefix(&prefix))
            .collect();
        require(
            values.len() == 1,
            &format!("expected one acceptance field: {key}"),
        )?;
        let value = values[0].trim();
        require(
            !value.is_empty()
                && (key == "Status"
                    || !matches!(value, "PENDING" | "NOT TESTED" | "NOT MEASURED" | "TBD")),
            &format!("missing acceptance evidence: {key}"),
        )?;
        Ok(value.to_owned())
    };
    require(field("Version")? == version, "acceptance version mismatch")?;
    require(
        field("Status")? == "APPROVED",
        "release not approved: docs/RELEASE-ACCEPTANCE.md must record Status: APPROVED after the evidence and checklist are complete",
    )?;
    for key in [
        "Maintainer",
        "Acceptance date",
        "Tested candidate commit",
        "Ubuntu environment",
        "Manual QA evidence",
        "Performance evidence",
        "Third-party review",
    ] {
        field(key)?;
    }
    let items: Vec<_> = record
        .lines()
        .filter(|l| l.trim_start().starts_with("- ["))
        .collect();
    require(
        items.len() >= 8 && items.iter().all(|l| l.trim_start().starts_with("- [x] ")),
        "missing or unchecked acceptance items",
    )?;
    Ok(())
}
fn read_json(path: &Path) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}
fn json_str<'a>(p: &'a Value, name: &str) -> Result<&'a str> {
    p[name]
        .as_str()
        .ok_or_else(|| format!("missing JSON string {name}").into())
}
fn notice_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    [
        "license",
        "licence",
        "copying",
        "notice",
        "copyright",
        "unlicense",
        "authors",
    ]
    .iter()
    .any(|prefix| {
        name.strip_prefix(*prefix)
            .is_some_and(|s| s.is_empty() || s.starts_with(['-', '_', '.', ' ']))
    })
}
fn add_notice(
    dest: &Path,
    inventory: &mut Vec<Value>,
    kind: &str,
    p: &Value,
    root: &Path,
) -> Result<()> {
    let folder = format!("{kind}-{:05}", inventory.len() + 1);
    let target = dest.join(&folder);
    fs::create_dir(&target)?;
    let mut sources = Vec::new();
    for e in entries(root)? {
        if e.file_type()?.is_file() && notice_name(&e.file_name().to_string_lossy()) {
            sources.push(e.path());
        }
    }
    if let Some(extra) = p["license_file"].as_str() {
        // Cargo may report an absolute path. Only copy regular files inside this package.
        if let (Ok(base), Ok(resolved)) = (root.canonicalize(), root.join(extra).canonicalize()) {
            if resolved.starts_with(base) && regular(&resolved) {
                sources.push(resolved);
            }
        }
    }
    let mut copied = Vec::new();
    for source in sources {
        let name = source.file_name().ok_or("invalid notice path")?;
        let to = target.join(name);
        if to.exists() {
            continue;
        }
        fs::copy(&source, to)?;
        copied.push(format!("{folder}/{}", name.to_string_lossy()));
    }
    let license = p["license"]
        .as_str()
        .or_else(|| p["license"]["type"].as_str())
        .filter(|s| !s.trim().is_empty());
    let repo = p["repository"]
        .as_str()
        .or_else(|| p["repository"]["url"].as_str())
        .or_else(|| p["source"].as_str());
    inventory.push(json!({"ecosystem":kind,"name":json_str(p,"name")?,"version":json_str(p,"version")?,"license":license.unwrap_or("REVIEW_REQUIRED"),"source":repo,"notice_files":copied,"review_required":license.is_none() || copied.is_empty()}));
    Ok(())
}
fn inspect_npm(
    root: &Path,
    dest: &Path,
    seen: &mut BTreeSet<(String, String)>,
    inventory: &mut Vec<Value>,
) -> Result<()> {
    let manifest = root.join("package.json");
    if !regular(&manifest) {
        return Ok(());
    }
    let p = read_json(&manifest)?;
    let key = (
        json_str(&p, "name")?.to_owned(),
        json_str(&p, "version")?.to_owned(),
    );
    if seen.insert(key) {
        add_notice(dest, inventory, "npm", &p, root)?;
    }
    Ok(())
}
fn collect_notices(metadata: &Value, store: &Path, dest: &Path) -> Result<()> {
    let root_id = metadata["resolve"]["root"]
        .as_str()
        .ok_or("missing Cargo resolve root")?;
    let mut packages = metadata["packages"]
        .as_array()
        .ok_or("missing Cargo packages")?
        .iter()
        .collect::<Vec<_>>();
    packages.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    let mut inventory = Vec::new();
    for p in packages {
        if json_str(p, "id")? == root_id {
            continue;
        }
        let root = Path::new(json_str(p, "manifest_path")?)
            .parent()
            .ok_or("invalid Cargo manifest path")?;
        add_notice(dest, &mut inventory, "cargo", p, root)?;
    }
    let cargo_count = inventory.len();
    require(cargo_count > 0, "empty Cargo dependency inventory")?;
    let mut seen = BTreeSet::new();
    for e in entries(store)? {
        if !e.file_type()?.is_dir() || e.file_name() == "node_modules" {
            continue;
        }
        let modules = e.path().join("node_modules");
        if !modules.is_dir() {
            continue;
        }
        for pkg in entries(&modules)? {
            if !pkg.file_type()?.is_dir() {
                continue;
            }
            if pkg.file_name().to_string_lossy().starts_with('@') {
                for scoped in entries(&pkg.path())? {
                    if scoped.file_type()?.is_dir() {
                        inspect_npm(&scoped.path(), dest, &mut seen, &mut inventory)?;
                    }
                }
            } else {
                inspect_npm(&pkg.path(), dest, &mut seen, &mut inventory)?;
            }
        }
    }
    require(
        inventory.len() > cargo_count,
        "empty npm dependency inventory",
    )?;
    let report = json!({"scope":"Conservative resolved Cargo and installed pnpm dependency inventory; includes build/dev packages; manual review required.","packages":inventory});
    fs::write(
        dest.join("inventory.json"),
        serde_json::to_string_pretty(&report)? + "\n",
    )?;
    Ok(())
}
fn package_path(root: &Path) -> Result<PathBuf> {
    let mut packages = Vec::new();
    for e in entries(&root.join("src-tauri/target/release/bundle/deb"))? {
        if e.file_type()?.is_file() && e.path().extension().is_some_and(|s| s == "deb") {
            packages.push(e.path());
        }
    }
    require(packages.len() == 1, "expected exactly one Debian package")?;
    Ok(packages.remove(0))
}
fn stage_release(root: &Path, version: &str, destination: &Path) -> Result<()> {
    require(stable_version(version), "invalid stable version")?;
    require(
        fs::symlink_metadata(destination).is_err_and(|e| e.kind() == io::ErrorKind::NotFound),
        "output must not already exist",
    )?;
    for file in ["package.json", "src-tauri/tauri.conf.json"] {
        require(
            json_str(&read_json(&root.join(file))?, "version")? == version,
            &format!("version mismatch in {file}"),
        )?;
    }
    let metadata: Value =
        serde_json::from_slice(&output(Command::new("cargo").current_dir(root).args([
            "metadata",
            "--manifest-path",
            "src-tauri/Cargo.toml",
            "--locked",
            "--format-version",
            "1",
            "--filter-platform",
            "x86_64-unknown-linux-gnu",
        ]))?)?;
    let root_id = json_str(&metadata["resolve"], "root")?;
    let package = metadata["packages"]
        .as_array()
        .ok_or("missing Cargo packages")?
        .iter()
        .find(|p| p["id"].as_str() == Some(root_id))
        .ok_or("missing Cargo root")?;
    require(
        json_str(package, "name")? == "faultquill" && json_str(package, "version")? == version,
        "Cargo/tag version mismatch",
    )?;
    let deb = package_path(root)?;
    verify_deb(&deb, Some(version))?;
    let temp = Temp::new()?;
    let notices = temp.0.join("notices");
    let assets = temp.0.join("assets");
    fs::create_dir(&notices)?;
    fs::create_dir(&assets)?;
    collect_notices(&metadata, &root.join("node_modules/.pnpm"), &notices)?;
    fs::copy(root.join("LICENSE"), notices.join("LICENSE"))?;
    fs::copy(
        root.join("docs/THIRD-PARTY-NOTICES.md"),
        notices.join("README.md"),
    )?;
    fs::copy(root.join("LICENSE"), assets.join("LICENSE"))?;
    let deb_name = format!("FaultQuill_{version}_amd64.deb");
    let notice_name = format!("FaultQuill_{version}_notices.tar.gz");
    fs::copy(deb, assets.join(&deb_name))?;
    output(
        Command::new("tar")
            .arg("-czf")
            .arg(assets.join(&notice_name))
            .arg("-C")
            .arg(&temp.0)
            .arg("notices"),
    )?;
    let checksums = output(
        Command::new("sha256sum")
            .current_dir(&assets)
            .arg("--")
            .arg(&deb_name)
            .arg(&notice_name)
            .arg("LICENSE"),
    )?;
    fs::write(assets.join("SHA256SUMS"), checksums)?;
    output(
        Command::new("sha256sum")
            .current_dir(&assets)
            .args(["-c", "SHA256SUMS"]),
    )?;
    // Exclusive creation. Never overwrite an existing output directory or release.
    fs::DirBuilder::new().mode(0o700).create(destination)?;
    for e in entries(&assets)? {
        fs::copy(e.path(), destination.join(e.file_name()))?;
    }
    println!(
        "Verified release assets staged in {}",
        destination.display()
    );
    Ok(())
}
fn run() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.as_slice() {
        [cmd,deb] if cmd == "verify-deb" => verify_deb(Path::new(deb),None),
        [cmd,deb,version] if cmd == "verify-deb" => verify_deb(Path::new(deb),Some(version)),
        [cmd,version] if cmd == "check-acceptance" => {
            check_acceptance(&fs::read_to_string("docs/RELEASE-ACCEPTANCE.md")?,version)?;
            println!("Recorded maintainer approval for {version}."); Ok(())
        }
        [cmd,version,destination] if cmd == "stage-release" => stage_release(&env::current_dir()?,version,Path::new(destination)),
        _ => Err("Usage: fq-release verify-deb PACKAGE [VERSION] | check-acceptance VERSION | stage-release VERSION NEW_OUTPUT_DIR".into()),
    }
}
fn main() {
    if let Err(e) = run() {
        eprintln!("fq-release: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_versions_and_dependencies() {
        for v in ["0.1.0", "1.0.0", "10.20.30"] {
            assert!(stable_version(v));
        }
        for v in ["v0.1.0", "01.1.0", "0.1", "0.1.0-beta", "a.1.0"] {
            assert!(!stable_version(v));
        }
        assert!(has_dep("libxcb1, xdg-utils (>= 1)", "xdg-utils"));
        assert!(!has_dep("fake-xdg-utils, xdg-utils-extra", "xdg-utils"));
    }
    #[test]
    fn desktop_fields_and_exec_are_checked() {
        assert!(valid_exec("faultquill"));
        assert!(valid_exec("\"/usr/bin/faultquill\" %U"));
        assert!(!valid_exec("faultquill --extra"));
        assert!(!valid_exec("other"));
        assert_eq!(
            desktop_field("[Desktop Entry]\nExec=faultquill\n[Other]\nExec=no", "Exec").unwrap(),
            "faultquill"
        );
        assert!(desktop_field("[Desktop Entry]\nExec=a\nExec=b", "Exec").is_err());
    }
    #[test]
    fn approval_requires_complete_evidence_and_checklist() {
        let mut record = "Version: 0.1.0\nStatus: APPROVED\n".to_owned();
        for key in [
            "Maintainer",
            "Acceptance date",
            "Tested candidate commit",
            "Ubuntu environment",
            "Manual QA evidence",
            "Performance evidence",
            "Third-party review",
        ] {
            record.push_str(&format!("{key}: fixture evidence\n"));
        }
        for _ in 0..8 {
            record.push_str("- [x] fixture\n");
        }
        assert!(check_acceptance(&record, "0.1.0").is_ok());
        assert!(check_acceptance(&record, "0.1.1").is_err());
        let pending = check_acceptance(&record.replace("APPROVED", "PENDING"), "0.1.0")
            .unwrap_err()
            .to_string();
        assert!(pending.contains("release not approved"));
        assert!(pending.contains("docs/RELEASE-ACCEPTANCE.md"));
        assert!(check_acceptance(&record.replacen("- [x]", "- [ ]", 1), "0.1.0").is_err());
        assert!(check_acceptance(
            &record.replace(
                "Performance evidence: fixture evidence",
                "Performance evidence: TBD"
            ),
            "0.1.0"
        )
        .is_err());
    }
    #[test]
    fn deb_fixture_checks_actual_contents() {
        let temp = Temp::new().unwrap();
        let p = temp.0.join("pkg");
        for dir in [
            "DEBIAN",
            "usr/bin",
            "usr/share/applications",
            "usr/share/icons/hicolor/128x128/apps",
        ] {
            fs::create_dir_all(p.join(dir)).unwrap();
        }
        fs::write(p.join("DEBIAN/control"),"Package: fault-quill\nVersion: 0.1.0\nArchitecture: amd64\nMaintainer: Fixture <fixture@example.invalid>\nDepends: xdg-utils, libreoffice-writer, libpipewire-0.3-0t64, libxcb1, libxcb-randr0, libdbus-1-3, libwayland-client0, libegl1, libgbm1\nDescription: release fixture\n").unwrap();
        let binary = p.join("usr/bin/faultquill");
        fs::write(&binary, "fixture").unwrap();
        fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();
        let desktop = p.join("usr/share/applications/FaultQuill.desktop");
        fs::write(
            &desktop,
            "[Desktop Entry]\nExec=faultquill\nIcon=fault-quill\n",
        )
        .unwrap();
        let icon = p.join("usr/share/icons/hicolor/128x128/apps/fault-quill.png");
        fs::write(&icon, b"fixture").unwrap();
        let deb = temp.0.join("fixture.deb");
        let build = || {
            output(Command::new("dpkg-deb").arg("--build").arg(&p).arg(&deb)).unwrap();
        };
        build();
        assert!(verify_deb(&deb, Some("0.1.0")).is_ok());
        assert!(verify_deb(&deb, Some("0.1.1")).is_err());
        let control = p.join("DEBIAN/control");
        let valid_control = fs::read_to_string(&control).unwrap();
        fs::write(&control, valid_control.replace("libreoffice-writer, ", "")).unwrap();
        build();
        assert!(verify_deb(&deb, None).is_err());
        fs::write(&control, valid_control).unwrap();
        fs::remove_file(&binary).unwrap();
        build();
        assert!(verify_deb(&deb, None).is_err());
        fs::write(&binary, "fixture").unwrap();
        fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(&desktop, "[Desktop Entry]\nExec=wrong\nIcon=fault-quill\n").unwrap();
        build();
        assert!(verify_deb(&deb, None).is_err());
        fs::write(
            &desktop,
            "[Desktop Entry]\nExec=faultquill\nIcon=fault-quill\n",
        )
        .unwrap();
        fs::remove_file(icon).unwrap();
        build();
        assert!(verify_deb(&deb, None).is_err());
    }
    #[test]
    fn notices_collect_both_ecosystems_and_flag_missing_text() {
        let temp = Temp::new().unwrap();
        let crate_dir = temp.0.join("crate");
        let store = temp.0.join("store");
        let npm = store.join("example@1/node_modules/example");
        let dest = temp.0.join("out");
        for p in [&crate_dir, &npm, &dest] {
            fs::create_dir_all(p).unwrap();
        }
        fs::write(crate_dir.join("LICENSE-MIT"), "fixture license").unwrap();
        fs::write(
            npm.join("package.json"),
            r#"{"name":"example","version":"1.0.0","license":"MIT"}"#,
        )
        .unwrap();
        let metadata = json!({"resolve":{"root":"root"},"packages":[{"id":"root"},{"id":"crate","name":"crate","version":"1.0.0","license":"MIT","manifest_path":crate_dir.join("Cargo.toml")}]});
        collect_notices(&metadata, &store, &dest).unwrap();
        let report = read_json(&dest.join("inventory.json")).unwrap();
        let packages = report["packages"].as_array().unwrap();
        assert_eq!(packages.len(), 2);
        assert_eq!(packages[0]["review_required"], false);
        assert_eq!(packages[1]["review_required"], true);
        assert_eq!(
            fs::read_to_string(dest.join(packages[0]["notice_files"][0].as_str().unwrap()))
                .unwrap(),
            "fixture license"
        );
    }
}
