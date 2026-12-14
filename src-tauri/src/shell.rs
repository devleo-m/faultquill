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
    fn wants_focus(self) -> bool {
        matches!(self, Self::IdleMenu | Self::ActiveMenu | Self::Form)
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

// Called only while Shell mutex is held, by a background worker. Never call
// from GTK event callbacks that would re-enter the mutex.
fn geometry(app: &AppHandle, kind: Option<PanelKind>) -> Result<()> {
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
    if let Some(kind) = kind {
        let panel = get(app, PANEL)?;
        let (w, h) = kind.size();
        let pw = physical(w, scale)?;
        let ph = physical(h, scale)?;
        let point = anchor::panel_position(
            (origin.x, origin.y),
            (size.width, size.height),
            (target.x, target.y, ws, ws),
            (pw, ph),
            scale,
        )?;
        let actual = native(panel.outer_size())?;
        if actual.width != pw || actual.height != ph {
            native(panel.set_size(PhysicalSize::new(pw, ph)))?;
        }
        let actual = native(panel.outer_position())?;
        if differs(actual.x, point.x) || differs(actual.y, point.y) {
            native(panel.set_position(point))?;
        }
    }
    Ok(())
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
            geometry(&app, None)?;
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
pub async fn widget_toggle(app: AppHandle, window: WebviewWindow) -> Result<()> {
    caller(&window, WIDGET)?;
    worker(move || {
        let shell = app.state::<Shell>();
        let s = shell.0.lock().map_err(|_| "Shell bloqueado")?;
        if !s.started || !s.status.ready || s.status.busy || s.capture || s.exiting {
            return Ok(());
        }
        native(app.emit_to(PANEL, "fq:widget-toggle", ()))
    })
    .await
}

#[tauri::command]
pub async fn show_panel(app: AppHandle, window: WebviewWindow, kind: PanelKind) -> Result<()> {
    caller(&window, PANEL)?;
    worker(move || {
        let shell = app.state::<Shell>();
        let mut s = shell.0.lock().map_err(|_| "Shell bloqueado")?;
        if s.capture || s.exiting {
            return Err("Painel indisponível durante captura/saída".into());
        }
        geometry(&app, Some(kind))?;
        native(window.show())?;
        s.panel = Some(kind);
        if kind.wants_focus() {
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
        // Release lock before returning Err; Drop will restore on early exit.
        drop(s);
        result?;
        Ok(guard)
    }
}

impl Drop for CaptureVisibility {
    fn drop(&mut self) {
        // Release the lock before native calls to avoid holding it during GTK dispatch.
        // E0597 workaround: use `let x = match ...; x` so the temporary PoisonError
        // is dropped at the semicolon before `shell` goes out of scope.
        let should_restore = {
            let shell = self.app.state::<Shell>();
            let x = match shell.0.lock() {
                Ok(mut s) => {
                    s.capture = false;
                    !s.exiting
                }
                Err(_) => return,
            };
            x
        }; // lock guard, shell borrow, and temporary all dropped here
        if should_restore {
            // Panel stays hidden; React explicitly opens form/notice as appropriate.
            let result = (|| {
                geometry(&self.app, None)?;
                native(get(&self.app, WIDGET)?.show())
            })();
            if let Err(e) = result {
                eprintln!("FaultQuill: restaurar widget: {e}");
            }
        }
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
            let result = (|| {
                let widget = get(&app, WIDGET)?;
                geometry(&app, panel)?;
                if !native(widget.is_visible())? {
                    native(widget.show())?;
                }
                if native(widget.is_minimized())? {
                    native(widget.unminimize())?;
                }
                if !native(widget.is_always_on_top())? {
                    native(widget.set_always_on_top(true))?;
                }
                Ok::<(), String>(())
            })();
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
