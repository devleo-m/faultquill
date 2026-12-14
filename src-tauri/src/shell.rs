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
struct CaptureEpoch {
    next: u64,
    active: Option<u64>,
}

impl CaptureEpoch {
    fn begin(&mut self) -> Result<u64> {
        if self.active.is_some() {
            return Err("Captura indisponível".into());
        }
        self.next = self
            .next
            .checked_add(1)
            .ok_or("Limite de sessões atingido")?;
        self.active = Some(self.next);
        Ok(self.next)
    }

    fn matches(&self, token: u64) -> bool {
        self.active == Some(token)
    }

    fn complete(&mut self, token: u64) {
        if self.matches(token) {
            self.active = None;
        }
    }

    fn busy(&self) -> bool {
        self.active.is_some()
    }
}

#[derive(Default)]
struct Inner {
    status: Snapshot,
    capture: CaptureEpoch,
    exiting: bool,
    panel: Option<PanelKind>,
}

impl Inner {
    fn may_restore_widget(&self) -> bool {
        !self.capture.busy() && !self.exiting
    }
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

fn finish_errors(errors: Vec<String>) -> Result<()> {
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

struct WidgetGeometry {
    target: tauri::PhysicalPosition<i32>,
    ws: u32,
    scale: f64,
    origin: (i32, i32),
    monitor_size: (u32, u32),
}

// Native geometry and visibility transitions are serialized by Shell in workers.
// GTK callbacks must never acquire Shell or wait for a Shell worker.
fn geometry_widget(app: &AppHandle) -> Result<WidgetGeometry> {
    let widget = get(app, WIDGET)?;
    let monitor = widget
        .primary_monitor()
        .ok()
        .flatten()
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
    match native(widget.is_minimized()) {
        Ok(true) => record_failure(&mut errors, "unminimize", native(widget.unminimize())),
        Ok(false) => {}
        Err(e) => errors.push(e),
    }
    match native(widget.is_visible()) {
        Ok(true) => {}
        Ok(false) => record_failure(&mut errors, "show", native(widget.show())),
        Err(e) => {
            errors.push(format!("is_visible: {e}"));
            record_failure(&mut errors, "show", native(widget.show()));
        }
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
    finish_errors(errors)
}

// Caller holds Shell. Recovery remains independent of panel positioning.
fn reconcile(app: &AppHandle, panel: Option<PanelKind>) -> Result<()> {
    let mut errors = Vec::new();
    let wg = geometry_widget(app);
    if let Err(ref e) = wg {
        errors.push(format!("geometry_widget: {e}"));
    }
    match get(app, WIDGET) {
        Ok(widget) => {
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
        Err(e) => errors.push(e),
    }
    if let (Ok(wg), Some(kind)) = (wg, panel) {
        record_failure(
            &mut errors,
            "geometry_panel",
            geometry_panel(app, kind, &wg),
        );
    }
    finish_errors(errors)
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
        // State publication must never be conditional on window geometry.
        // The native reconciler owns startup and retries even before React is ready.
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
        if !s.may_restore_widget() || !s.status.ready || s.status.busy {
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
        if s.capture.busy() || s.exiting {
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
        if s.capture.busy()
            || s.exiting
            || !matches!(s.panel, Some(PanelKind::IdleMenu | PanelKind::ActiveMenu))
        {
            return Ok(false);
        }
        #[cfg(target_os = "linux")]
        {
            // Crossing events remain authoritative after leaving XWayland.
            // The frontend's dismissal grace period allows crossing the gap.
            Ok(app
                .state::<std::sync::Arc<crate::hover::PointerPresence>>()
                .inside())
        }
        #[cfg(not(target_os = "linux"))]
        {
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
        }
    })
    .await
}

/// Normal paths call finish().await; Drop is only a token-scoped fallback.
pub struct CaptureVisibility {
    app: AppHandle,
    token: u64,
    armed: bool,
}

impl CaptureVisibility {
    pub fn begin(app: &AppHandle) -> Result<Self> {
        let shell = app.state::<Shell>();
        let mut s = shell.0.lock().map_err(|_| "Shell bloqueado")?;
        if s.exiting {
            return Err("Captura indisponível".into());
        }
        let token = s.capture.begin()?;
        s.panel = None;
        let result = (|| {
            native(get(app, PANEL)?.hide())?;
            native(get(app, WIDGET)?.hide())
        })();
        if let Err(error) = result {
            // Same worker and lock: complete even on partial hide failure.
            if let Err(e) = reconcile(app, None) {
                eprintln!("FaultQuill: restaurar após falha ao ocultar: {e}");
            }
            s.capture.complete(token);
            return Err(error);
        }
        Ok(Self {
            app: app.clone(),
            token,
            armed: true,
        })
    }

    pub async fn finish(mut self) {
        let app = self.app.clone();
        let token = self.token;
        match worker(move || restore_after_capture(&app, token)).await {
            Ok(()) => self.armed = false,
            Err(e) => {
                // An already-confirmed PNG is not lost because restoration failed.
                // The reconciler retries visibility; the fallback is token-scoped.
                eprintln!("FaultQuill: restaurar widget: {e}");
            }
        }
    }
}

impl Drop for CaptureVisibility {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        let app = self.app.clone();
        let token = self.token;
        tauri::async_runtime::spawn_blocking(move || {
            if let Err(e) = restore_after_capture(&app, token) {
                eprintln!("FaultQuill: fallback de captura: {e}");
            }
        });
    }
}

fn restore_after_capture(app: &AppHandle, token: u64) -> Result<()> {
    let shell = app.state::<Shell>();
    let mut s = shell.0.lock().map_err(|_| "Shell bloqueado")?;
    if !s.capture.matches(token) {
        return Ok(());
    }
    // Keep the lock and token through native calls: no new capture, reconciler
    // or second-instance callback can race with this restoration.
    let result = if s.exiting {
        Ok(())
    } else {
        reconcile(app, None)
    };
    s.capture.complete(token);
    result
}

#[tauri::command]
pub async fn quit_shell(app: AppHandle, window: WebviewWindow) -> Result<()> {
    caller(&window, PANEL)?;
    worker(move || {
        let shell = app.state::<Shell>();
        {
            let mut s = shell.0.lock().map_err(|_| "Shell bloqueado")?;
            if s.capture.busy() || s.status.active {
                return Err("Finalize o relatório antes de sair".into());
            }
            s.exiting = true;
        }
        app.exit(0);
        Ok(())
    })
    .await
}

/// Called on a blocking worker by the single-instance callback.
pub fn recover_existing_instance(app: &AppHandle) -> Result<()> {
    let Some(shell) = app.try_state::<Shell>() else {
        return Ok(());
    };
    let s = shell.0.lock().map_err(|_| "Shell bloqueado")?;
    if !s.may_restore_widget() {
        return Ok(());
    }
    // Preserve panel/form; the guard remains held until restoration completes.
    reconcile(app, None)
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
            if !s.may_restore_widget() {
                continue;
            }
            match reconcile(&app, s.panel) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_capture_token_cannot_complete_new_capture() {
        let mut capture = CaptureEpoch::default();
        let first = capture.begin().unwrap();
        assert!(capture.begin().is_err());
        capture.complete(first);
        let second = capture.begin().unwrap();
        assert_ne!(first, second);
        capture.complete(first);
        assert!(capture.matches(second));
        capture.complete(second);
        capture.complete(second);
        assert!(!capture.busy());
    }

    #[test]
    fn restoration_is_blocked_during_capture_and_exit() {
        let mut shell = Inner::default();
        // Startup does not depend on a successful frontend publication.
        assert!(!shell.status.ready);
        assert!(shell.may_restore_widget());
        let token = shell.capture.begin().unwrap();
        assert!(!shell.may_restore_widget());
        shell.capture.complete(token);
        assert!(shell.may_restore_widget());
        shell.exiting = true;
        assert!(!shell.may_restore_widget());
    }
}
