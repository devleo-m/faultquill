use crate::anchor;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, PhysicalSize, WebviewWindow};

type Result<T> = std::result::Result<T, String>;
const WIDGET: &str = "widget";
const PANEL: &str = "main";

#[derive(Clone, Debug, Default, Serialize)]
pub struct Snapshot {
    pub revision: u64,
    pub ready: bool,
    pub active: bool,
    pub item_count: usize,
    pub busy: bool,
    pub menu_open: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Status {
    pub ready: bool,
    pub active: bool,
    pub item_count: usize,
    pub busy: bool,
    pub menu_open: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PanelKind {
    IdleMenu,
    ActiveMenu,
    Form,
    Success,
    Error,
}

impl PanelKind {
    fn size(self) -> (u32, u32) {
        match self {
            Self::IdleMenu => (200, 100),
            Self::ActiveMenu => (200, 140),
            Self::Form => (324, 460),
            Self::Success => (276, 112),
            Self::Error => (276, 200),
        }
    }
}

#[derive(Default)]
struct Inner {
    status: Snapshot,
    started: bool,
    capture: bool,
    exiting: bool,
    panel: Option<PanelKind>,
}

#[derive(Default)]
pub struct Shell(Mutex<Inner>);

fn native<T>(r: tauri::Result<T>) -> Result<T> {
    r.map_err(|e| e.to_string())
}
fn get(app: &AppHandle, label: &str) -> Result<WebviewWindow> {
    app.get_webview_window(label)
        .ok_or_else(|| format!("Janela {label} indisponível"))
}
fn caller(window: &WebviewWindow, label: &str) -> Result<()> {
    if window.label() == label {
        Ok(())
    } else {
        Err("Comando não permitido para esta janela".into())
    }
}
fn physical(logical: u32, scale: f64) -> Result<u32> {
    let v = (f64::from(logical) * scale).round();
    if !v.is_finite() || v < 1.0 || v > f64::from(u32::MAX) {
        return Err("Escala inválida".into());
    }
    Ok(v as u32)
}
fn differs(a: i32, b: i32) -> bool {
    (i64::from(a) - i64::from(b)).abs() > 1
}

fn record_failure(errors: &mut Vec<String>, name: &str, result: Result<()>) {
    if let Err(error) = result {
        errors.push(format!("{name}: {error}"));
    }
}

struct WidgetGeometry {
    target: tauri::PhysicalPosition<i32>,
    ws: u32,
    scale: f64,
    origin: (i32, i32),
    monitor_size: (u32, u32),
}

// Positions the widget and returns geometry data needed for panel positioning.
// Called only while Shell mutex is held or from a background worker; never from
// a GTK event callback that would re-enter the mutex.
fn geometry_widget(app: &AppHandle) -> Result<WidgetGeometry> {
    let widget = get(app, WIDGET)?;
    let monitor = native(widget.primary_monitor())?
        .or_else(|| widget.current_monitor().ok().flatten())
        .ok_or("Monitor indisponível")?;
    let origin = monitor.position();
    let size = monitor.size();
    let scale = monitor.scale_factor();
    let ws = physical(48, scale)?;
    let target = anchor::position(
        (origin.x, origin.y),
        (size.width, size.height),
        (ws, ws),
        scale,
    )?;
    let actual_size = native(widget.outer_size())?;
    if actual_size.width != ws || actual_size.height != ws {
        native(widget.set_size(PhysicalSize::new(ws, ws)))?;
    }
    let actual = native(widget.outer_position())?;
    if differs(actual.x, target.x) || differs(actual.y, target.y) {
        native(widget.set_position(target))?;
    }
    Ok(WidgetGeometry {
        target,
        ws,
        scale,
        origin: (origin.x, origin.y),
        monitor_size: (size.width, size.height),
    })
}

// Positions the panel using stable widget geometry. Does not move or resize the widget.
fn geometry_panel(app: &AppHandle, kind: PanelKind, wg: &WidgetGeometry) -> Result<()> {
    let panel = get(app, PANEL)?;
    let (w, h) = kind.size();
    let pw = physical(w, wg.scale)?;
    let ph = physical(h, wg.scale)?;
    let point = anchor::panel_position(
        wg.origin,
        wg.monitor_size,
        (wg.target.x, wg.target.y, wg.ws, wg.ws),
        (pw, ph),
        wg.scale,
    )?;
    let actual = native(panel.outer_size())?;
    if actual.width != pw || actual.height != ph {
        native(panel.set_size(PhysicalSize::new(pw, ph)))?;
    }
    let actual = native(panel.outer_position())?;
    if differs(actual.x, point.x) || differs(actual.y, point.y) {
        native(panel.set_position(point))?;
    }
    Ok(())
}

fn recover_widget_visibility(widget: &WebviewWindow) -> Result<()> {
    let mut errors = Vec::new();
    let minimized = native(widget.is_minimized());
    match minimized {
        Ok(true) => record_failure(&mut errors, "unminimize", native(widget.unminimize())),
        Ok(false) => {}
        Err(e) => errors.push(e),
    }
    match native(widget.is_visible()) {
        Ok(true) => {}
        Ok(false) => record_failure(&mut errors, "show", native(widget.show())),
        Err(e) => errors.push(e),
    }
    match native(widget.is_always_on_top()) {
        Ok(true) => {}
        Ok(false) => record_failure(
            &mut errors,
            "always_on_top",
            native(widget.set_always_on_top(true)),
        ),
        Err(e) => errors.push(e),
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

async fn worker<T: Send + 'static>(job: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(job)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn widget_snapshot(app: AppHandle, window: WebviewWindow) -> Result<Snapshot> {
    caller(&window, WIDGET)?;
    worker(move || {
        let shell = app.state::<Shell>();
        let state = shell.0.lock().map_err(|_| "Shell bloqueado")?;
        Ok(state.status.clone())
    })
    .await
}

#[tauri::command]
pub async fn publish_widget(app: AppHandle, window: WebviewWindow, status: Status) -> Result<()> {
    caller(&window, PANEL)?;
    worker(move || {
        let shell = app.state::<Shell>();
        let mut s = shell.0.lock().map_err(|_| "Shell bloqueado")?;
        s.status = Snapshot {
            revision: s.status.revision.saturating_add(1),
            ready: status.ready,
            active: status.active,
            item_count: status.item_count,
            busy: status.busy,
            menu_open: status.menu_open,
        };
        if !s.started && !s.capture && !s.exiting {
            geometry_widget(&app)?;
            let widget = get(&app, WIDGET)?;
            native(widget.set_always_on_top(true))?;
            native(widget.set_visible_on_all_workspaces(true))?;
            native(widget.show())?;
            s.started = true;
        }
        native(app.emit_to(WIDGET, "fq:widget-state", s.status.clone()))
    })
    .await
}

#[tauri::command]
pub async fn widget_open(app: AppHandle, window: WebviewWindow, focus: bool) -> Result<()> {
    caller(&window, WIDGET)?;
    worker(move || {
        let shell = app.state::<Shell>();
        let s = shell.0.lock().map_err(|_| "Shell bloqueado")?;
        if !s.started || !s.status.ready || s.status.busy || s.capture || s.exiting {
            return Ok(());
        }
        native(app.emit_to(PANEL, "fq:widget-open", focus))
    })
    .await
}

#[tauri::command]
pub async fn show_panel(
    app: AppHandle,
    window: WebviewWindow,
    kind: PanelKind,
    focus: bool,
) -> Result<()> {
    caller(&window, PANEL)?;
    worker(move || {
        let shell = app.state::<Shell>();
        let mut s = shell.0.lock().map_err(|_| "Shell bloqueado")?;
        if s.capture || s.exiting {
            return Err("Painel indisponível durante captura/saída".into());
        }
        let wg = geometry_widget(&app)?;
        geometry_panel(&app, kind, &wg)?;
        native(window.show())?;
        s.panel = Some(kind);
        if focus {
            native(window.set_focus())?;
        }
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn hide_panel(app: AppHandle, window: WebviewWindow) -> Result<()> {
    caller(&window, PANEL)?;
    worker(move || {
        let shell = app.state::<Shell>();
        let mut s = shell.0.lock().map_err(|_| "Shell bloqueado")?;
        native(window.hide())?;
        s.panel = None;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn pointer_in_menu(app: AppHandle, window: WebviewWindow) -> Result<bool> {
    caller(&window, PANEL)?;
    worker(move || {
        let shell = app.state::<Shell>();
        let s = shell.0.lock().map_err(|_| "Shell bloqueado")?;
        if s.capture
            || s.exiting
            || !matches!(s.panel, Some(PanelKind::IdleMenu | PanelKind::ActiveMenu))
        {
            return Ok(false);
        }
        drop(s);
        let widget = get(&app, WIDGET)?;
        let point = native(widget.cursor_position())?;
        fn window_bounds(w: &WebviewWindow) -> Result<crate::hover::Bounds> {
            let pos = native(w.outer_position())?;
            let size = native(w.outer_size())?;
            Ok(crate::hover::Bounds {
                x: f64::from(pos.x),
                y: f64::from(pos.y),
                width: f64::from(size.width),
                height: f64::from(size.height),
            })
        }
        Ok(crate::hover::contains_menu_region(
            window_bounds(&widget)?,
            window_bounds(&window)?,
            (point.x, point.y),
        ))
    })
    .await
}

/// Guard that hides panel + widget while capture is in progress and restores
/// the widget on drop. Acquire via [`CaptureVisibility::begin`] in a
/// `spawn_blocking` worker; keep alive until overlay is fully torn down.
pub struct CaptureVisibility {
    app: AppHandle,
}

impl CaptureVisibility {
    pub fn begin(app: &AppHandle) -> Result<Self> {
        let shell = app.state::<Shell>();
        let mut s = shell.0.lock().map_err(|_| "Shell bloqueado")?;
        if s.capture || s.exiting {
            return Err("Captura indisponível".into());
        }
        s.capture = true;
        s.panel = None;
        let guard = Self { app: app.clone() };
        let result = (|| {
            native(get(app, PANEL)?.hide())?;
            native(get(app, WIDGET)?.hide())
        })();
        drop(s);
        result?;
        Ok(guard)
    }
}

impl Drop for CaptureVisibility {
    fn drop(&mut self) {
        let app = self.app.clone();
        // Spawn to serialize restoration after the capture completes without
        // holding the mutex during GTK calls, and to re-verify state.
        tauri::async_runtime::spawn_blocking(move || restore_after_capture(&app));
    }
}

fn restore_after_capture(app: &AppHandle) {
    let shell = app.state::<Shell>();
    // Phase 1: set capture=false and check exiting.
    let should_restore = match shell.0.lock() {
        Ok(mut s) => {
            s.capture = false;
            !s.exiting
        }
        Err(_) => return,
    };
    if !should_restore {
        return;
    }
    // Phase 2: re-verify under lock before native calls.
    // A new capture begun between phase 1 and here will have set capture=true.
    match shell.0.lock() {
        Ok(s) if s.capture || s.exiting => return,
        Err(_) => return,
        Ok(_) => {}
    }
    // Phase 3: restore widget. Panel stays hidden; React opens form/notice as needed.
    let result: Result<()> = (|| {
        geometry_widget(app)?;
        let widget = get(app, WIDGET)?;
        recover_widget_visibility(&widget)?;
        native(widget.set_visible_on_all_workspaces(true))
    })();
    if let Err(e) = result {
        eprintln!("FaultQuill: restaurar widget: {e}");
    }
}

#[tauri::command]
pub async fn quit_shell(app: AppHandle, window: WebviewWindow) -> Result<()> {
    caller(&window, PANEL)?;
    worker(move || {
        let shell = app.state::<Shell>();
        {
            let mut s = shell.0.lock().map_err(|_| "Shell bloqueado")?;
            if s.capture || s.status.active {
                return Err("Finalize o relatório antes de sair".into());
            }
            s.exiting = true;
        }
        app.exit(0);
        Ok(())
    })
    .await
}

/// Called by the single-instance plugin callback when a second process starts.
/// Recovers widget visibility so the existing instance is visible to the user.
/// Must not panic; uses try_state to guard against early callback before setup.
pub fn recover_existing_instance(app: &AppHandle) -> Result<()> {
    let shell = match app.try_state::<Shell>() {
        Some(s) => s,
        None => return Ok(()),
    };
    let (started, capture, exiting) = {
        let s = shell.0.lock().map_err(|_| "Shell bloqueado")?;
        (s.started, s.capture, s.exiting)
    };
    if !started || capture || exiting {
        return Ok(());
    }
    let mut errors = Vec::new();
    if let Err(e) = geometry_widget(app) {
        errors.push(format!("geometry_widget: {e}"));
    }
    if let Some(widget) = app.get_webview_window(WIDGET) {
        record_failure(
            &mut errors,
            "visibility",
            recover_widget_visibility(&widget),
        );
        record_failure(
            &mut errors,
            "workspaces",
            native(widget.set_visible_on_all_workspaces(true)),
        );
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

pub fn start_reconciler(app: AppHandle) {
    std::thread::spawn(move || {
        let mut last_error: Option<String> = None;
        loop {
            std::thread::sleep(std::time::Duration::from_millis(1000));
            let shell = app.state::<Shell>();
            let Ok(s) = shell.0.lock() else {
                break;
            };
            if s.exiting {
                break;
            }
            if !s.started || s.capture {
                continue;
            }
            let panel = s.panel;
            // Hold the lock during geometry/native calls to serialize with
            // other shell operations (same pattern as the original reconciler).
            let result: Result<()> = reconcile_tick(&app, panel);
            fn reconcile_tick(app: &AppHandle, panel: Option<PanelKind>) -> Result<()> {
                let mut errors = Vec::new();
                let wg = geometry_widget(app);
                if let Err(ref e) = wg {
                    errors.push(format!("geometry_widget: {e}"));
                }
                if let Some(widget) = app.get_webview_window(WIDGET) {
                    record_failure(
                        &mut errors,
                        "visibility",
                        recover_widget_visibility(&widget),
                    );
                    record_failure(
                        &mut errors,
                        "workspaces",
                        native(widget.set_visible_on_all_workspaces(true)),
                    );
                }
                if let (Ok(wg), Some(kind)) = (wg, panel) {
                    record_failure(
                        &mut errors,
                        "geometry_panel",
                        geometry_panel(app, kind, &wg),
                    );
                }
                if errors.is_empty() {
                    Ok(())
                } else {
                    Err(errors.join("; "))
                }
            }
            match result {
                Ok(()) => last_error = None,
                Err(e) if last_error.as_ref() != Some(&e) => {
                    eprintln!("FaultQuill: reconciliação: {e}");
                    last_error = Some(e);
                }
                Err(_) => {}
            }
        }
    });
}
