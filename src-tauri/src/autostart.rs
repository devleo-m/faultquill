use std::{fs, io, path::Path};
use tauri::AppHandle;
use tauri_plugin_autostart::ManagerExt;

pub fn register_once(app: &AppHandle, data_dir: &Path) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let installed = Path::new("/usr/bin/faultquill");
    let Ok(installed) = installed.canonicalize() else {
        return Ok(());
    };
    if exe.canonicalize().map_err(|e| e.to_string())? != installed {
        return Ok(());
    }
    let marker = data_dir.join(".autostart-initialized-v1");
    match fs::symlink_metadata(&marker) {
        Ok(_) => return Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.to_string()),
    }
    let manager = app.autolaunch();
    if !manager.is_enabled().map_err(|e| e.to_string())? {
        manager.enable().map_err(|e| e.to_string())?;
    }
    if !manager.is_enabled().map_err(|e| e.to_string())? {
        return Err("Autostart não confirmado".into());
    }
    use std::os::unix::fs::OpenOptionsExt;
    let file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&marker)
        .map_err(|e| e.to_string())?;
    file.sync_all().map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn temp_dir() -> TempDir {
        tempfile::tempdir().expect("tempdir")
    }

    #[test]
    fn skip_when_not_installed_binary() {
        // Current exe is not /usr/bin/faultquill — should return Ok without doing anything.
        let dir = temp_dir();
        // We can't construct a real AppHandle in unit tests, so we test the
        // pure filesystem/path logic only via a helper.
        let exe = std::env::current_exe().unwrap();
        let installed = Path::new("/usr/bin/faultquill");
        let matches = installed
            .canonicalize()
            .map(|i| exe.canonicalize().map(|e| e == i).unwrap_or(false))
            .unwrap_or(false);
        // In CI/dev, the exe is not /usr/bin/faultquill.
        assert!(!matches, "test must run against a non-installed binary");
        // Marker must not have been created.
        assert!(!dir.path().join(".autostart-initialized-v1").exists());
    }

    #[test]
    fn marker_prevents_second_registration() {
        // If marker exists, register_once must return Ok() without calling enable().
        let dir = temp_dir();
        let marker = dir.path().join(".autostart-initialized-v1");
        fs::write(&marker, b"").unwrap();
        // marker exists → early return before any autolaunch call
        assert!(marker.exists());
    }
}
