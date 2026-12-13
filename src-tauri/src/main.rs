mod capture;
mod shortcut;
mod workspace;

use serde::Serialize;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use tauri::{Manager, State};
use tauri_plugin_dialog::DialogExt;
use workspace::{
    findings::{capture_with, FindingInput},
    Store, Workspace,
};

#[derive(Debug, Serialize)]
struct RuntimeInfo {
    version: &'static str,
    platform: &'static str,
    architecture: &'static str,
}

#[tauri::command]
fn runtime_info() -> RuntimeInfo {
    RuntimeInfo {
        version: env!("CARGO_PKG_VERSION"),
        platform: std::env::consts::OS,
        architecture: std::env::consts::ARCH,
    }
}

type ManagedStore = Mutex<Store>;
type CaptureGate = Mutex<()>;
#[derive(Default)]
struct CaptureControl(Mutex<Option<Arc<AtomicBool>>>);
struct CaptureTicket<'a> {
    control: &'a CaptureControl,
    cancelled: Arc<AtomicBool>,
}
impl CaptureControl {
    fn begin(&self) -> CommandResult<CaptureTicket<'_>> {
        let mut current = self.0.lock().map_err(|_| "Capture control unavailable")?;
        if current.is_some() {
            return Err("Capture already running".into());
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        *current = Some(Arc::clone(&cancelled));
        Ok(CaptureTicket {
            control: self,
            cancelled,
        })
    }
    fn cancel(&self) -> CommandResult<bool> {
        let current = self.0.lock().map_err(|_| "Capture control unavailable")?;
        if let Some(flag) = current.as_ref() {
            flag.store(true, Ordering::Release);
            Ok(true)
        } else {
            Ok(false)
        }
    }
}
impl CaptureTicket<'_> {
    fn seal(&self) -> CommandResult<bool> {
        let mut current = self
            .control
            .0
            .lock()
            .map_err(|_| "Capture control unavailable")?;
        let cancelled = self.cancelled.load(Ordering::Acquire);
        *current = None;
        Ok(cancelled)
    }
}
impl Drop for CaptureTicket<'_> {
    fn drop(&mut self) {
        if let Ok(mut current) = self.control.0.lock() {
            *current = None;
        }
    }
}
type CommandResult<T> = Result<T, String>;

fn with_store<T>(
    state: &State<'_, ManagedStore>,
    action: impl FnOnce(&Store) -> CommandResult<T>,
) -> CommandResult<T> {
    let store = state
        .lock()
        .map_err(|_| "Workspace lock failed".to_string())?;
    action(&store)
}

#[tauri::command]
async fn get_workspace(app: tauri::AppHandle) -> CommandResult<Workspace> {
    tauri::async_runtime::spawn_blocking(move || {
        let gate = app.state::<CaptureGate>();
        let _guard = gate.lock().map_err(|_| "Workspace recovery lock failed")?;
        let state = app.state::<ManagedStore>();
        with_store(&state, Store::recover_snapshot)
    })
    .await
    .map_err(|_| "Workspace recovery task failed".to_string())?
}

#[tauri::command]
async fn create_project(app: tauri::AppHandle, name: String) -> CommandResult<Option<Workspace>> {
    let name = workspace::clean_label(&name)?;
    tauri::async_runtime::spawn_blocking(move || {
        let Some(selected) = app
            .dialog()
            .file()
            .set_title("Select QA output folder")
            .blocking_pick_folder()
        else {
            return Ok(None);
        };
        let path = selected
            .into_path()
            .map_err(|_| "Select a local filesystem folder".to_string())?;
        let gate = app.state::<CaptureGate>();
        let _guard = gate
            .try_lock()
            .map_err(|_| "A capture or finding operation is already running")?;
        let state = app.state::<ManagedStore>();
        with_store(&state, |store| store.create_project(&name, &path)).map(Some)
    })
    .await
    .map_err(|_| "Folder selection task failed".to_string())?
}

#[tauri::command]
async fn start_session(
    app: tauri::AppHandle,
    project_id: String,
    title: String,
) -> CommandResult<Workspace> {
    tauri::async_runtime::spawn_blocking(move || {
        let gate = app.state::<CaptureGate>();
        let _guard = gate
            .try_lock()
            .map_err(|_| "A capture or finding operation is already running")?;
        let state = app.state::<ManagedStore>();
        with_store(&state, |store| store.start_session(&project_id, &title))
    })
    .await
    .map_err(|_| "Start session task failed".to_string())?
}

#[tauri::command]
async fn finalize_session(app: tauri::AppHandle, session_id: String) -> CommandResult<Workspace> {
    tauri::async_runtime::spawn_blocking(move || {
        let gate = app.state::<CaptureGate>();
        let _guard = gate
            .try_lock()
            .map_err(|_| "A capture or finding operation is already running")?;
        let state = app.state::<ManagedStore>();
        with_store(&state, |store| store.finalize_session(&session_id))
    })
    .await
    .map_err(|_| "Finalize session task failed".to_string())?
}

#[tauri::command]
fn cancel_capture(control: State<'_, CaptureControl>) -> CommandResult<bool> {
    control.cancel()
}

#[tauri::command]
async fn save_draft_text(
    app: tauri::AppHandle,
    session_id: String,
    draft_id: String,
    input: FindingInput,
) -> CommandResult<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let gate = app.state::<CaptureGate>();
        let _guard = gate
            .try_lock()
            .map_err(|_| "A capture or finding operation is already running")?;
        let state = app.state::<ManagedStore>();
        with_store(&state, |store| {
            store.save_draft_text(&session_id, &draft_id, input)
        })
    })
    .await
    .map_err(|_| "Draft autosave task failed".to_string())?
}

#[tauri::command]
async fn capture_evidence(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    session_id: String,
) -> CommandResult<Option<Workspace>> {
    tauri::async_runtime::spawn_blocking(move || {
        let gate = app.state::<CaptureGate>();
        let _guard = gate
            .try_lock()
            .map_err(|_| "A capture or finding operation is already running")?;
        let state = app.state::<ManagedStore>();
        with_store(&state, |store| store.check_capture(&session_id))?;
        let control = app.state::<CaptureControl>();
        let ticket = control.begin()?;
        window
            .minimize()
            .map_err(|_| "Cannot minimize FaultQuill before capture")?;
        // Allow the compositor to present the underlying window. This is a target-Ubuntu
        // heuristic, not a guarantee; verify with real captures on the workstation.
        std::thread::sleep(std::time::Duration::from_millis(300));
        let result = capture_with(
            &capture::Flameshot {
                cancel: &ticket.cancelled,
            },
            |bytes| {
                if ticket.seal()? {
                    return Ok(None);
                }
                with_store(&state, |store| store.append_evidence(&session_id, bytes)).map(Some)
            },
        );
        let restore = window.unminimize();
        let show = window.show();
        let focus = window.set_focus();
        if restore.is_err() || show.is_err() || focus.is_err() {
            eprintln!("FaultQuill: restore the window from the Ubuntu dock if necessary");
        }
        result
    })
    .await
    .map_err(|_| "Capture task failed; reload workspace".to_string())?
}

#[tauri::command]
async fn save_finding(
    app: tauri::AppHandle,
    session_id: String,
    input: FindingInput,
) -> CommandResult<Workspace> {
    tauri::async_runtime::spawn_blocking(move || {
        let gate = app.state::<CaptureGate>();
        let _guard = gate
            .try_lock()
            .map_err(|_| "A capture or finding operation is already running")?;
        let state = app.state::<ManagedStore>();
        with_store(&state, |store| store.save_finding(&session_id, input))
    })
    .await
    .map_err(|_| "Save task failed; reload workspace".to_string())?
}

#[tauri::command]
async fn discard_draft(app: tauri::AppHandle, session_id: String) -> CommandResult<Workspace> {
    tauri::async_runtime::spawn_blocking(move || {
        let gate = app.state::<CaptureGate>();
        let _guard = gate
            .try_lock()
            .map_err(|_| "A capture or finding operation is already running")?;
        let state = app.state::<ManagedStore>();
        with_store(&state, |store| store.discard_draft(&session_id))
    })
    .await
    .map_err(|_| "Discard task failed; reload workspace".to_string())?
}

#[tauri::command]
async fn update_finding(
    app: tauri::AppHandle,
    session_id: String,
    finding_id: String,
    input: FindingInput,
) -> CommandResult<Workspace> {
    tauri::async_runtime::spawn_blocking(move || {
        let gate = app.state::<CaptureGate>();
        let _guard = gate
            .try_lock()
            .map_err(|_| "A capture or finding operation is already running")?;
        let state = app.state::<ManagedStore>();
        with_store(&state, |store| {
            store.update_finding(&session_id, &finding_id, input)
        })
    })
    .await
    .map_err(|_| "Update task failed; reload workspace".to_string())?
}

#[tauri::command]
async fn delete_finding(
    app: tauri::AppHandle,
    session_id: String,
    finding_id: String,
) -> CommandResult<Workspace> {
    tauri::async_runtime::spawn_blocking(move || {
        let gate = app.state::<CaptureGate>();
        let _guard = gate
            .try_lock()
            .map_err(|_| "A capture or finding operation is already running")?;
        let state = app.state::<ManagedStore>();
        with_store(&state, |store| {
            store.delete_finding(&session_id, &finding_id)
        })
    })
    .await
    .map_err(|_| "Delete task failed; reload workspace".to_string())?
}

#[tauri::command]
fn minimize_window(window: tauri::WebviewWindow) -> CommandResult<()> {
    window
        .minimize()
        .map_err(|_| "Cannot minimize window; use the desktop window controls".into())
}

#[tauri::command]
async fn review_session(
    app: tauri::AppHandle,
    project_id: String,
    session_id: String,
) -> CommandResult<workspace::findings::reports::SessionReview> {
    tauri::async_runtime::spawn_blocking(move || {
        let gate = app.state::<CaptureGate>();
        let _guard = gate.try_lock().map_err(|_| "Workspace is busy")?;
        let state = app.state::<ManagedStore>();
        with_store(&state, |store| {
            store.review_session(&project_id, &session_id)
        })
    })
    .await
    .map_err(|_| "Review task failed".to_string())?
}

#[tauri::command]
async fn regenerate_report(
    app: tauri::AppHandle,
    project_id: String,
    session_id: String,
) -> CommandResult<workspace::findings::reports::SessionReview> {
    tauri::async_runtime::spawn_blocking(move || {
        let gate = app.state::<CaptureGate>();
        let _guard = gate.try_lock().map_err(|_| "Workspace is busy")?;
        let state = app.state::<ManagedStore>();
        with_store(&state, |store| {
            store.regenerate_report(&project_id, &session_id)
        })
    })
    .await
    .map_err(|_| "Report task failed".to_string())?
}

#[tauri::command]
async fn evidence_preview(
    app: tauri::AppHandle,
    project_id: String,
    session_id: String,
    finding_id: Option<String>,
    draft_id: Option<String>,
    index: usize,
) -> CommandResult<Vec<u8>> {
    tauri::async_runtime::spawn_blocking(move || {
        let gate = app.state::<CaptureGate>();
        let _guard = gate.try_lock().map_err(|_| "Workspace is busy")?;
        let state = app.state::<ManagedStore>();
        with_store(&state, |store| {
            store.evidence_preview(
                &project_id,
                &session_id,
                finding_id.as_deref(),
                draft_id.as_deref(),
                index,
            )
        })
    })
    .await
    .map_err(|_| "Preview task failed".to_string())?
}

#[tauri::command]
async fn open_session_folder(
    app: tauri::AppHandle,
    project_id: String,
    session_id: String,
) -> CommandResult<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let gate = app.state::<CaptureGate>();
        let _guard = gate.try_lock().map_err(|_| "Workspace is busy")?;
        let state = app.state::<ManagedStore>();
        with_store(&state, |store| {
            store.open_session_folder(&project_id, &session_id)
        })
    })
    .await
    .map_err(|_| "File manager task failed".to_string())?
}

#[tauri::command]
fn shortcut_status(state: State<'_, shortcut::Status>) -> CommandResult<()> {
    state.inner().startup.clone()?;
    if !state.inner().alive.load(Ordering::Relaxed) {
        return Err("Shortcut listener stopped; restart FaultQuill to retry".into());
    }
    Ok(())
}

fn main() {
    // A shortcut invocation must never start a second WebView or open the store.
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() == Some(std::ffi::OsStr::new("--capture")) {
        if args.next().is_some() {
            eprintln!("Usage: faultquill --capture");
            std::process::exit(2);
        }
        if let Err(error) = shortcut::request() {
            eprintln!("FaultQuill: {error}");
            std::process::exit(1);
        }
        return;
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let root = app.path().app_data_dir()?;
            let store = Store::open(root).map_err(std::io::Error::other)?;
            app.manage(Mutex::new(store));
            app.manage(CaptureGate::new(()));
            app.manage(CaptureControl::default());
            // Manual capture remains available if the desktop runtime is unsuitable.
            let status = shortcut::start(app.handle().clone());
            if status.startup.is_err() {
                eprintln!(
                    "FaultQuill: global shortcut unavailable; manual capture remains enabled"
                );
            }
            app.manage(status);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            runtime_info,
            get_workspace,
            create_project,
            start_session,
            finalize_session,
            minimize_window,
            capture_evidence,
            save_finding,
            discard_draft,
            cancel_capture,
            save_draft_text,
            update_finding,
            delete_finding,
            review_session,
            regenerate_report,
            evidence_preview,
            open_session_folder,
            shortcut_status
        ])
        .run(tauri::generate_context!())
        .expect("failed to run FaultQuill desktop application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_info_reports_build_metadata() {
        let info = runtime_info();
        assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
        assert_eq!(info.platform, std::env::consts::OS);
        assert_eq!(info.architecture, std::env::consts::ARCH);
    }
}
