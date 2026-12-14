mod anchor;
mod autostart;
mod capture;
mod export_bundle;
mod hover;
mod report;
mod shell;
mod store;

use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use std::sync::{mpsc, Mutex};
use tauri::{Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;

type CommandResult<T> = Result<T, String>;
type ManagedStore = Mutex<store::Store>;

#[derive(Default)]
struct ExportControl(std::sync::atomic::AtomicBool);

struct ExportGuard<'a>(&'a std::sync::atomic::AtomicBool);
impl Drop for ExportGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, std::sync::atomic::Ordering::Release);
    }
}

fn utc_date(now_secs: u64) -> String {
    let days = now_secs / 86400;
    let z = days + 719468;
    let era = z / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

struct CaptureSession {
    frame: capture::Frame,
    preview: capture::Preview,
    tx: mpsc::SyncSender<Option<String>>,
}

type CaptureControl = Mutex<Option<CaptureSession>>;
type CaptureChannel = (
    mpsc::Receiver<Option<String>>,
    mpsc::SyncSender<Option<String>>,
);

#[tauri::command]
async fn get_report_state(state: State<'_, ManagedStore>) -> CommandResult<store::ReportState> {
    let s = state.lock().map_err(|_| "Store lock failed")?;
    s.get_state()
}

#[tauri::command]
async fn start_report(
    state: State<'_, ManagedStore>,
    export: State<'_, ExportControl>,
) -> CommandResult<store::ReportState> {
    if export.0.load(std::sync::atomic::Ordering::Acquire) {
        return Err("Uma exportação está em andamento".into());
    }
    let s = state.lock().map_err(|_| "Store lock failed")?;
    if export.0.load(std::sync::atomic::Ordering::Acquire) {
        return Err("Uma exportação está em andamento".into());
    }
    s.start_report()
}

#[tauri::command]
async fn cancel_report(
    state: State<'_, ManagedStore>,
    export: State<'_, ExportControl>,
) -> CommandResult<()> {
    if export.0.load(std::sync::atomic::Ordering::Acquire) {
        return Err("Uma exportação está em andamento".into());
    }
    let s = state.lock().map_err(|_| "Store lock failed")?;
    if export.0.load(std::sync::atomic::Ordering::Acquire) {
        return Err("Uma exportação está em andamento".into());
    }
    s.cancel_report()
}

// The caller owns the shell capture token throughout this operation.
async fn capture_frame(app: &tauri::AppHandle) -> CommandResult<CaptureChannel> {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || -> CommandResult<CaptureChannel> {
        let control = app.state::<CaptureControl>();
        let mut slot = control
            .try_lock()
            .map_err(|_| "Uma captura já está em andamento")?;
        if slot.is_some() {
            return Err("Finalize ou cancele a captura anterior".into());
        }
        {
            let state = app.state::<ManagedStore>();
            let store = state.lock().map_err(|_| "Store lock failed")?;
            if !store.get_state()?.active {
                return Err("Inicie um relatório antes de capturar".into());
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(350));
        let frame = capture::Frame::capture_primary()?;
        let preview = frame.preview()?;
        let (tx, rx) = mpsc::sync_channel::<Option<String>>(1);
        let cancel_tx = tx.clone();
        *slot = Some(CaptureSession { frame, preview, tx });
        Ok((rx, cancel_tx))
    })
    .await
    .map_err(|_| "Captura interrompida; reinicie o FaultQuill se necessário".to_string())?
}

async fn run_capture_overlay(
    app: &tauri::AppHandle,
    rx: mpsc::Receiver<Option<String>>,
    cancel_tx: mpsc::SyncSender<Option<String>>,
) -> CommandResult<Option<String>> {
    let monitor = app
        .primary_monitor()
        .map_err(|e| e.to_string())?
        .ok_or("Não foi possível obter informações do monitor principal")?;
    let pos = monitor.position();
    let size = monitor.size();
    let scale = monitor.scale_factor();
    if !scale.is_finite() || scale <= 0.0 {
        return Err("Escala do monitor inválida".into());
    }
    let overlay =
        WebviewWindowBuilder::new(app, "capture-overlay", WebviewUrl::App("index.html".into()))
            .title("FaultQuill — Captura")
            .decorations(false)
            .transparent(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .resizable(false)
            .visible(false)
            .position(f64::from(pos.x) / scale, f64::from(pos.y) / scale)
            .inner_size(
                f64::from(size.width) / scale,
                f64::from(size.height) / scale,
            )
            .build()
            .map_err(|e| format!("Não foi possível criar o capturador: {e}"))?;

    overlay.on_window_event(move |event| {
        if matches!(event, tauri::WindowEvent::Destroyed) {
            let _ = cancel_tx.try_send(None);
        }
    });

    let result = match overlay.show() {
        Ok(()) => match tauri::async_runtime::spawn_blocking(move || rx.recv()).await {
            Ok(Ok(value)) => Ok(value),
            Ok(Err(_)) => Err("Canal de captura encerrado sem resultado".into()),
            Err(_) => Err("Canal de captura falhou".into()),
        },
        Err(e) => Err(format!("Não foi possível exibir o capturador: {e}")),
    };
    // Finish or cancel: remove the overlay before the shell can restore the widget.
    if app.get_webview_window("capture-overlay").is_some() {
        if let Err(e) = overlay.destroy() {
            eprintln!("FaultQuill overlay cleanup: {e}");
            if let Err(hide_error) = overlay.hide() {
                eprintln!("FaultQuill overlay hide: {hide_error}");
            }
        }
    }
    result
}

async fn capture_inner(app: &tauri::AppHandle) -> CommandResult<Option<String>> {
    let (rx, cancel_tx) = capture_frame(app).await?;
    let result = run_capture_overlay(app, rx, cancel_tx).await;
    // No other capture can begin while the shell token is active.
    let clear = {
        let control = app.state::<CaptureControl>();
        let result = control
            .lock()
            .map(|mut slot| *slot = None)
            .map_err(|_| "Não foi possível limpar o estado da captura".to_string());
        result
    };
    clear?;
    result
}

/// Return to React only after the shell has completed the matching capture.
#[tauri::command]
async fn capture_screenshot(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
) -> CommandResult<Option<String>> {
    if window.label() != "main" {
        return Err("Comando não permitido para esta janela".into());
    }
    let begin_app = app.clone();
    let visibility =
        tauri::async_runtime::spawn_blocking(move || shell::CaptureVisibility::begin(&begin_app))
            .await
            .map_err(|_| "Captura interrompida".to_string())??;
    // All ordinary error paths after begin converge here, including capture,
    // monitor, overlay creation, channel, confirmation and cancellation.
    let result = capture_inner(&app).await;
    visibility.finish().await;
    result
}

#[tauri::command]
async fn get_capture_preview(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
) -> CommandResult<capture::Preview> {
    if window.label() != "capture-overlay" {
        return Err("Comando não permitido para esta janela".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let control = app.state::<CaptureControl>();
        let slot = control.lock().map_err(|_| "Captura bloqueada")?;
        let session = slot.as_ref().ok_or("Nenhuma captura em andamento")?;
        Ok(session.preview.clone())
    })
    .await
    .map_err(|_| "Falha ao obter preview da captura".to_string())?
}

#[tauri::command]
async fn finish_capture(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    crop: capture::Rect,
    marks: Vec<capture::Rect>,
) -> CommandResult<()> {
    if window.label() != "capture-overlay" {
        return Err("Comando não permitido para esta janela".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let control = app.state::<CaptureControl>();
        let mut slot = control.try_lock().map_err(|_| "Captura ocupada")?;
        let session = slot.as_ref().ok_or("Nenhuma captura em andamento")?;
        let bytes = session.frame.finish(crop, &marks)?;
        let b64 = B64.encode(bytes);
        let _ = session.tx.try_send(Some(b64));
        *slot = None;
        Ok(())
    })
    .await
    .map_err(|_| "Falha ao finalizar a captura".to_string())?
}

#[tauri::command]
async fn discard_capture(app: tauri::AppHandle, window: tauri::WebviewWindow) -> CommandResult<()> {
    if window.label() != "capture-overlay" {
        return Err("Comando não permitido para esta janela".into());
    }
    let control = app.state::<CaptureControl>();
    let mut slot = control
        .try_lock()
        .map_err(|_| "Captura ainda em andamento")?;
    if let Some(session) = slot.take() {
        let _ = session.tx.try_send(None);
    }
    Ok(())
}

#[tauri::command]
async fn add_item(
    state: State<'_, ManagedStore>,
    export: State<'_, ExportControl>,
    title: String,
    text: String,
    image_base64: Option<String>,
) -> CommandResult<store::ReportState> {
    if export.0.load(std::sync::atomic::Ordering::Acquire) {
        return Err("Uma exportação está em andamento".into());
    }
    let image_bytes = if let Some(b64) = image_base64 {
        if b64.len() > capture::MAX_PNG.div_ceil(3) * 4 {
            return Err("Imagem excede o limite permitido".into());
        }
        let bytes = B64.decode(b64).map_err(|_| "Imagem inválida (encoding)")?;
        Some(bytes)
    } else {
        None
    };
    let s = state.lock().map_err(|_| "Store lock failed")?;
    if export.0.load(std::sync::atomic::Ordering::Acquire) {
        return Err("Uma exportação está em andamento".into());
    }
    s.add_item(title, text, image_bytes)
}

#[tauri::command]
async fn save_report(app: tauri::AppHandle, window: tauri::WebviewWindow) -> CommandResult<bool> {
    use std::sync::atomic::Ordering;
    if window.label() != "main" {
        return Err("Comando não permitido para esta janela".into());
    }
    let export = app.state::<ExportControl>();
    if export
        .0
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return Err("Uma exportação já está em andamento".into());
    }
    let _guard = ExportGuard(&export.0);
    {
        let state = app.state::<ManagedStore>();
        let s = state.lock().map_err(|_| "Store lock failed")?;
        if !s.get_state()?.active {
            return Err("Nenhum relatório ativo para salvar".into());
        }
    }
    let now_secs = store::now_unix()?;
    let date = utc_date(now_secs);
    let dialog_app = app.clone();
    let path = tauri::async_runtime::spawn_blocking(move || {
        dialog_app
            .dialog()
            .file()
            .set_title("Escolha a pasta para o relatório (PDF, ODT e ZIP)")
            .blocking_pick_folder()
    })
    .await
    .map_err(|_| "Falha no seletor de destino")?;
    let Some(path) = path else {
        return Ok(false);
    };
    let chosen = path
        .into_path()
        .map_err(|_| "Caminho de destino inválido")?;
    let private_root = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let work_app = app.clone();
    tauri::async_runtime::spawn_blocking(move || -> CommandResult<bool> {
        let state = work_app.state::<ManagedStore>();
        let s = state.lock().map_err(|_| "Store lock failed")?;
        let (items, draft_dir) = s.take_draft()?.ok_or("Nenhum relatório ativo")?;
        export_bundle::generate(&items, &draft_dir, &chosen, &private_root, &date, now_secs)?;
        s.complete_export()?;
        Ok(true)
    })
    .await
    .map_err(|_| "Falha na tarefa de exportação; confira o destino e o rascunho")?
}

/// Clear WebKit's minimum requests before configuring floating windows.
/// The panel must remain programmatically resizable: GTK otherwise pins it to
/// its initial 324×460 allocation even when a compact menu is requested.
#[cfg(target_os = "linux")]
fn configure_floating_windows_gtk(app: &tauri::AppHandle) {
    use gtk::glib::object::Cast;
    use gtk::prelude::{ContainerExt, GtkWindowExt, WidgetExt};

    fn clear_min(w: &gtk::Widget) {
        w.set_size_request(1, 1);
        if let Ok(container) = w.clone().downcast::<gtk::Container>() {
            for child in container.children() {
                clear_min(&child);
            }
        }
    }

    for (label, width, height) in [("widget", 48, 48), ("main", 324, 460)] {
        let Some(win) = app.get_webview_window(label) else {
            continue;
        };
        let gtk_win = match win.gtk_window() {
            Ok(w) => w,
            Err(e) => {
                eprintln!("FaultQuill: gtk_window {label}: {e}");
                continue;
            }
        };
        let pointer = app
            .state::<std::sync::Arc<hover::PointerPresence>>()
            .inner()
            .clone();
        let surface = if label == "widget" {
            hover::PointerPresence::WIDGET
        } else {
            hover::PointerPresence::PANEL
        };
        let entered = pointer.clone();
        gtk_win.connect_enter_notify_event(move |_, event| {
            // Moving between the toplevel and its WebKit child is not an exit.
            if event.detail() != gdk::NotifyType::Inferior {
                entered.update(surface, true);
            }
            gtk::glib::Propagation::Proceed
        });
        let left = pointer.clone();
        gtk_win.connect_leave_notify_event(move |_, event| {
            if event.detail() != gdk::NotifyType::Inferior {
                left.update(surface, false);
            }
            gtk::glib::Propagation::Proceed
        });
        gtk_win.connect_unmap(move |_| pointer.update(surface, false));

        gtk_win.set_resizable(true);
        for child in gtk_win.children() {
            clear_min(&child);
        }
        gtk_win.resize(width, height);

        if label == "widget" {
            // Float above Wayland-native windows on GNOME. Only the widget has
            // a fixed size; the panel changes size for menus, forms and notices.
            gtk_win.set_type_hint(gdk::WindowTypeHint::Dock);
            gtk_win.set_resizable(false);
        }
    }
}

#[cfg(target_os = "linux")]
fn configure_window_backend() {
    let session = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
    let has_x11 = std::env::var_os("DISPLAY").is_some_and(|display| !display.is_empty());
    if session.eq_ignore_ascii_case("wayland") && has_x11 {
        // Force X11/XWayland so GTK honours set_position on this Ubuntu/GNOME session.
        // XDG_SESSION_TYPE and WAYLAND_DISPLAY are intentionally preserved so XCap
        // can still capture Wayland windows.
        std::env::set_var("GDK_BACKEND", "x11");
    }
}

fn main() {
    #[cfg(target_os = "linux")]
    configure_window_backend();

    tauri::Builder::default()
        // Single-instance must be first to intercept second-process attempts.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let app = app.clone();
            tauri::async_runtime::spawn_blocking(move || {
                if let Err(e) = shell::recover_existing_instance(&app) {
                    eprintln!("FaultQuill: recuperação de instância: {e}");
                }
            });
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let s = store::Store::open(&data_dir).map_err(std::io::Error::other)?;
            app.manage(Mutex::new(s));
            app.manage(CaptureControl::new(None));
            app.manage(ExportControl::default());
            app.manage(shell::Shell::default());
            #[cfg(target_os = "linux")]
            app.manage(std::sync::Arc::new(hover::PointerPresence::default()));

            // Prevent external close requests on main and widget windows.
            for label in ["main", "widget"] {
                if let Some(win) = app.get_webview_window(label) {
                    win.on_window_event(|event| {
                        if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                            api.prevent_close();
                        }
                    });
                }
            }

            #[cfg(target_os = "linux")]
            configure_floating_windows_gtk(app.handle());

            shell::start_reconciler(app.handle().clone());

            if let Err(e) = autostart::register_once(app.handle(), &data_dir) {
                eprintln!("FaultQuill: autostart: {e}");
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_report_state,
            start_report,
            cancel_report,
            capture_screenshot,
            get_capture_preview,
            finish_capture,
            discard_capture,
            add_item,
            save_report,
            shell::widget_snapshot,
            shell::publish_widget,
            shell::widget_open,
            shell::show_panel,
            shell::hide_panel,
            shell::pointer_in_menu,
            shell::quit_shell,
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

    #[test]
    fn utc_date_known_timestamps() {
        assert_eq!(super::utc_date(0), "1970-01-01");
        assert_eq!(super::utc_date(1797206400), "2026-12-14");
        assert_eq!(super::utc_date(951782400), "2000-02-29");
        assert_eq!(super::utc_date(1797206399), "2026-12-13");
    }
}
