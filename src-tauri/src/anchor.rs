use tauri::PhysicalPosition;

// The user's new decision: same right-middle anchor, 4 logical px from edge.
const MARGIN: f64 = 4.0;

pub fn position(
    origin: (i32, i32),
    monitor: (u32, u32),
    window: (u32, u32),
    scale: f64,
) -> Result<PhysicalPosition<i32>, String> {
    if !scale.is_finite()
        || scale <= 0.0
        || monitor.0 == 0
        || monitor.1 == 0
        || window.0 == 0
        || window.1 == 0
        || window.0 > monitor.0
        || window.1 > monitor.1
    {
        return Err("Geometria inválida para ancorar o widget".into());
    }
    let margin = (MARGIN * scale).round() as i64;
    let x = i64::from(origin.0) + (i64::from(monitor.0) - i64::from(window.0) - margin).max(0);
    let y = i64::from(origin.1) + (i64::from(monitor.1) - i64::from(window.1)) / 2;
    Ok(PhysicalPosition::new(
        i32::try_from(x).map_err(|_| "Coordenada X inválida")?,
        i32::try_from(y).map_err(|_| "Coordenada Y inválida")?,
    ))
}

pub fn panel_position(
    origin: (i32, i32),
    monitor: (u32, u32),
    widget: (i32, i32, u32, u32),
    panel: (u32, u32),
    scale: f64,
) -> Result<PhysicalPosition<i32>, String> {
    if !scale.is_finite()
        || scale <= 0.0
        || panel.0 == 0
        || panel.1 == 0
        || panel.0 > monitor.0
        || panel.1 > monitor.1
        || widget.2 == 0
        || widget.3 == 0
    {
        return Err("Geometria inválida do painel".into());
    }
    let left = i64::from(origin.0);
    let top = i64::from(origin.1);
    let gap = (8.0 * scale).round() as i64;
    let x = i64::from(widget.0) - gap - i64::from(panel.0);
    if x < left {
        return Err("Monitor sem espaço para o painel à esquerda".into());
    }
    let center = i64::from(widget.1) + i64::from(widget.3) / 2;
    let y = (center - i64::from(panel.1) / 2)
        .clamp(top, top + i64::from(monitor.1) - i64::from(panel.1));
    Ok(PhysicalPosition::new(
        i32::try_from(x).map_err(|_| "Coordenada X inválida")?,
        i32::try_from(y).map_err(|_| "Coordenada Y inválida")?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_monitor() {
        assert_eq!(
            position((0, 0), (1920, 1080), (48, 48), 1.0).unwrap(),
            PhysicalPosition::new(1868, 516)
        );
    }
    #[test]
    fn hidpi() {
        assert_eq!(
            position((0, 0), (3840, 2160), (96, 96), 2.0).unwrap(),
            PhysicalPosition::new(3736, 1032)
        );
    }
    #[test]
    fn fractional_scale_and_negative_origin() {
        assert_eq!(
            position((-1920, 0), (1920, 1080), (60, 60), 1.25).unwrap(),
            PhysicalPosition::new(-65, 510)
        );
    }
    #[test]
    fn wider_menu_keeps_right_edge() {
        let a = position((0, 0), (1920, 1080), (64, 64), 1.0).unwrap();
        let b = position((0, 0), (1920, 1080), (248, 120), 1.0).unwrap();
        assert_eq!(a.x + 64, b.x + 248);
    }
    #[test]
    fn invalid_geometry() {
        assert!(position((0, 0), (1920, 1080), (64, 64), 0.0).is_err());
        assert!(position((0, 0), (1920, 1080), (2000, 64), 1.0).is_err());
    }
    #[test]
    fn panel_1080p_scale1() {
        let widget = (1868, 516, 48, 48);
        let result = panel_position((0, 0), (1920, 1080), widget, (248, 128), 1.0).unwrap();
        assert_eq!(result, PhysicalPosition::new(1612, 476));
    }
    #[test]
    fn panel_4k_scale2() {
        let widget = (3736, 1032, 96, 96);
        let result = panel_position((0, 0), (3840, 2160), widget, (496, 256), 2.0).unwrap();
        assert_eq!(result, PhysicalPosition::new(3224, 952));
    }
    #[test]
    fn panel_widget_position_independent_of_panel_size() {
        let widget = (1868, 516, 48, 48);
        let w1 = panel_position((0, 0), (1920, 1080), widget, (248, 128), 1.0).unwrap();
        let w2 = panel_position((0, 0), (1920, 1080), widget, (100, 80), 1.0).unwrap();
        assert_eq!(w1.x + 248, widget.0 - 8);
        assert_eq!(w2.x + 100, widget.0 - 8);
    }
    #[test]
    fn panel_negative_origin() {
        let widget = (-100, 500, 48, 48);
        let result = panel_position((-1920, 0), (1920, 1080), widget, (200, 100), 1.0).unwrap();
        assert_eq!(result, PhysicalPosition::new(-308, 474));
    }
    #[test]
    fn panel_fractional_scale_125() {
        let ws = 60;
        let pos = position((0, 0), (1920, 1080), (ws, ws), 1.25).unwrap();
        let widget = (pos.x, pos.y, ws, ws);
        let result = panel_position((0, 0), (1920, 1080), widget, (250, 125), 1.25).unwrap();
        assert_eq!(result.x, pos.x - 10 - 250);
    }
    #[test]
    fn panel_clamped_to_top() {
        let result =
            panel_position((0, 0), (1920, 1080), (1868, 0, 48, 48), (200, 400), 1.0).unwrap();
        assert_eq!(result.y, 0);
    }
    #[test]
    fn panel_clamped_to_bottom() {
        let result =
            panel_position((0, 0), (1920, 1080), (1868, 1040, 48, 48), (200, 400), 1.0).unwrap();
        assert_eq!(result.y, 680);
    }
    #[test]
    fn panel_too_wide_for_monitor_error() {
        assert!(
            panel_position((0, 0), (1920, 1080), (1868, 516, 48, 48), (2000, 100), 1.0).is_err()
        );
    }
    #[test]
    fn panel_no_space_left_error() {
        assert!(panel_position((0, 0), (1920, 1080), (0, 516, 48, 48), (100, 100), 1.0).is_err());
    }
    #[test]
    fn panel_invalid_scale_error() {
        assert!(
            panel_position((0, 0), (1920, 1080), (1868, 516, 48, 48), (200, 100), 0.0).is_err()
        );
        assert!(panel_position(
            (0, 0),
            (1920, 1080),
            (1868, 516, 48, 48),
            (200, 100),
            f64::NAN
        )
        .is_err());
    }
}
