mod capture;
mod workspace;

use serde::Serialize;
use std::sync::Mutex;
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
fn get_workspace(state: State<'_, ManagedStore>) -> CommandResult<Workspace> {
    with_store(&state, Store::snapshot)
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
        let state = app.state::<ManagedStore>();
        with_store(&state, |store| store.create_project(&name, &path)).map(Some)
    })
    .await
    .map_err(|_| "Folder selection task failed".to_string())?
}

#[tauri::command]
fn start_session(
    state: State<'_, ManagedStore>,
    project_id: String,
    title: String,
) -> CommandResult<Workspace> {
    with_store(&state, |store| store.start_session(&project_id, &title))
}

#[tauri::command]
fn finalize_session(
    state: State<'_, ManagedStore>,
    gate: State<'_, CaptureGate>,
    session_id: String,
) -> CommandResult<Workspace> {
    let _guard = gate
        .try_lock()
        .map_err(|_| "A capture or finding operation is already running")?;
    with_store(&state, |store| store.finalize_session(&session_id))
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
        window
            .minimize()
            .map_err(|_| "Cannot minimize FaultQuill before capture")?;
        // Allow the compositor to present the underlying window. This is a target-Ubuntu
        // heuristic, not a guarantee; verify with real captures on the workstation.
        std::thread::sleep(std::time::Duration::from_millis(300));
        let result = capture_with(&capture::Flameshot, |bytes| {
            with_store(&state, |store| store.append_evidence(&session_id, bytes))
        });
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

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let root = app.path().app_data_dir()?;
            let store = Store::open(root).map_err(std::io::Error::other)?;
            app.manage(Mutex::new(store));
            app.manage(CaptureGate::new(()));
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
            update_finding,
            delete_finding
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
