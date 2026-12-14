mod capture;
mod report;
mod store;

use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use std::sync::{
    atomic::AtomicBool,
    Arc, Mutex,
};
use tauri::{Manager, State};
use tauri_plugin_dialog::DialogExt;

type CommandResult<T> = Result<T, String>;
type ManagedStore = Mutex<store::Store>;

struct CaptureControl(Mutex<Option<Arc<AtomicBool>>>);
impl Default for CaptureControl {
    fn default() -> Self {
        Self(Mutex::new(None))
    }
}
impl CaptureControl {
    fn begin(&self) -> CommandResult<Arc<AtomicBool>> {
        let mut guard = self.0.lock().map_err(|_| "Capture lock unavailable")?;
        if guard.is_some() {
            return Err("Uma captura já está em andamento".into());
        }
        let flag = Arc::new(AtomicBool::new(false));
        *guard = Some(Arc::clone(&flag));
        Ok(flag)
    }
    fn finish(&self) {
        if let Ok(mut guard) = self.0.lock() {
            *guard = None;
        }
    }
}

#[tauri::command]
async fn get_report_state(
    state: State<'_, ManagedStore>,
) -> CommandResult<store::ReportState> {
    let s = state.lock().map_err(|_| "Store lock failed")?;
    s.get_state()
}

#[tauri::command]
async fn start_report(state: State<'_, ManagedStore>) -> CommandResult<store::ReportState> {
    let s = state.lock().map_err(|_| "Store lock failed")?;
    s.start_report()
}

#[tauri::command]
async fn cancel_report(state: State<'_, ManagedStore>) -> CommandResult<()> {
    let s = state.lock().map_err(|_| "Store lock failed")?;
    s.cancel_report()
}

#[tauri::command]
async fn capture_screenshot(
    window: tauri::WebviewWindow,
    control: State<'_, CaptureControl>,
) -> CommandResult<Option<String>> {
    let cancel = control.begin()?;

    let hide_result = window.hide();
    if hide_result.is_err() {
        let _ = window.minimize();
    }
    // Allow compositor to remove the widget from the frame before Flameshot renders.
    std::thread::sleep(std::time::Duration::from_millis(350));

    let result = capture::Flameshot { cancel: &cancel }.capture_raw();

    let _ = window.show();
    let _ = window.set_focus();
    control.finish();

    match result? {
        None => Ok(None),
        Some(bytes) => {
            capture::validate_png(&bytes)?;
            Ok(Some(B64.encode(&bytes)))
        }
    }
}

#[tauri::command]
async fn add_item(
    state: State<'_, ManagedStore>,
    title: String,
    text: String,
    image_base64: Option<String>,
) -> CommandResult<store::ReportState> {
    let image_bytes = if let Some(b64) = image_base64 {
        let bytes = B64.decode(b64).map_err(|_| "Imagem inválida (encoding)")?;
        Some(bytes)
    } else {
        None
    };
    let s = state.lock().map_err(|_| "Store lock failed")?;
    s.add_item(title, text, image_bytes)
}

#[tauri::command]
async fn save_report(
    app: tauri::AppHandle,
    state: State<'_, ManagedStore>,
    date: String,
) -> CommandResult<bool> {
    let (items, draft_dir) = {
        let s = state.lock().map_err(|_| "Store lock failed")?;
        match s.take_draft()? {
            Some(v) => v,
            None => return Err("Nenhum relatório ativo para salvar".into()),
        }
    };

    let stem = {
        let now = store::now_unix().unwrap_or(0);
        format!("relatorio_{now}")
    };

    let path = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title("Salvar relatório")
            .add_filter("Markdown", &["md"])
            .set_file_name(format!("{stem}.md"))
            .blocking_save_file()
    })
    .await
    .map_err(|_| "Dialog task failed")?;

    let Some(path) = path else {
        return Ok(false);
    };

    let dest = path.into_path().map_err(|_| "Caminho de destino inválido")?;

    report::generate(&items, &draft_dir, &dest, &date)?;

    // Clear the draft after successful save.
    {
        let s = state.lock().map_err(|_| "Store lock failed")?;
        s.cancel_report()?;
    }

    Ok(true)
}

// Resizes the window while keeping its right edge pinned to the same screen position.
// This prevents the widget from drifting when the menu expands to the left.
#[tauri::command]
async fn resize_widget(
    window: tauri::WebviewWindow,
    width: f64,
    height: f64,
) -> CommandResult<()> {
    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    let pos   = window.outer_position().map_err(|e| e.to_string())?;
    let size  = window.outer_size().map_err(|e| e.to_string())?;

    let right_edge     = pos.x + size.width as i32;
    let new_phys_width = (width * scale).round() as i32;
    let new_x          = right_edge - new_phys_width;

    window
        .set_position(tauri::PhysicalPosition::new(new_x, pos.y))
        .map_err(|e| e.to_string())?;
    window
        .set_size(tauri::LogicalSize::new(width, height))
        .map_err(|e| e.to_string())?;

    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let s = store::Store::open(&data_dir).map_err(std::io::Error::other)?;
            app.manage(Mutex::new(s));
            app.manage(CaptureControl::default());

            // Position the window on the right side of the primary monitor.
            if let Some(window) = app.get_webview_window("main") {
                if let Some(monitor) = window.primary_monitor().ok().flatten() {
                    let size = monitor.size();
                    let scale = monitor.scale_factor();
                    let win_size = window.outer_size().unwrap_or(tauri::PhysicalSize {
                        width: 76,
                        height: 76,
                    });
                    let x = ((size.width as f64 - win_size.width as f64) / scale) as i32 - 16;
                    let y = ((size.height as f64 * 0.35) / scale) as i32;
                    let _ = window.set_position(tauri::PhysicalPosition { x, y });
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_report_state,
            start_report,
            cancel_report,
            capture_screenshot,
            add_item,
            save_report,
            resize_widget,
        ])
        .run(tauri::generate_context!())
        .expect("failed to run FaultQuill");
}

#[cfg(test)]
mod tests {
    #[test]
    fn sanity() {
        assert_eq!(2 + 2, 4);
    }
}
