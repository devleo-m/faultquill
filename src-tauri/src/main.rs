mod workspace;

use serde::Serialize;
use std::sync::Mutex;
use tauri::{Manager, State};
use tauri_plugin_dialog::DialogExt;
use workspace::{Store, Workspace};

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
    session_id: String,
) -> CommandResult<Workspace> {
    with_store(&state, |store| store.finalize_session(&session_id))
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
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            runtime_info,
            get_workspace,
            create_project,
            start_session,
            finalize_session,
            minimize_window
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
