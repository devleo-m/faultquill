use tauri::PhysicalPosition;

const MARGIN: f64 = 16.0;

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
            position((0, 0), (1920, 1080), (64, 64), 1.0).unwrap(),
            PhysicalPosition::new(1840, 508)
        );
    }
    #[test]
    fn hidpi() {
        assert_eq!(
            position((0, 0), (3840, 2160), (128, 128), 2.0).unwrap(),
            PhysicalPosition::new(3680, 1016)
        );
    }
    #[test]
    fn fractional_scale_and_negative_origin() {
        assert_eq!(
            position((-1920, 0), (1920, 1080), (80, 80), 1.25).unwrap(),
            PhysicalPosition::new(-100, 500)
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

    // panel_position tests — verify 1080p@1× and 4K@2×
    #[test]
    fn panel_1080p_scale1() {
        // widget 48×48 at (1856,516); panel 248×128
        let widget = (1856_i32, 516_i32, 48_u32, 48_u32);
        let result = panel_position((0, 0), (1920, 1080), widget, (248, 128), 1.0).unwrap();
        assert_eq!(result, PhysicalPosition::new(1600, 476));
    }

    #[test]
    fn panel_4k_scale2() {
        // widget 96×96 at (3712,1032); panel 496×256
        let widget = (3712_i32, 1032_i32, 96_u32, 96_u32);
        let result = panel_position((0, 0), (3840, 2160), widget, (496, 256), 2.0).unwrap();
        assert_eq!(result, PhysicalPosition::new(3200, 952));
    }

    #[test]
    fn panel_widget_position_independent_of_panel_size() {
        // Different panel sizes must not shift the widget anchor point.
        let w1 =
            panel_position((0, 0), (1920, 1080), (1856, 516, 48, 48), (248, 128), 1.0).unwrap();
        let w2 = panel_position((0, 0), (1920, 1080), (1856, 516, 48, 48), (100, 80), 1.0).unwrap();
        // Widget at 1856: both panels have right edge at widget.x - gap
        assert_eq!(w1.x + 248_i32, 1856 - 8);
        assert_eq!(w2.x + 100_i32, 1856 - 8);
    }

    #[test]
    fn panel_negative_origin() {
        // Widget on a secondary monitor to the left of primary
        let widget = (-100_i32, 500_i32, 48_u32, 48_u32);
        let result = panel_position((-1920, 0), (1920, 1080), widget, (200, 100), 1.0).unwrap();
        assert_eq!(result.x, -100 - 8 - 200); // = -308
        assert_eq!(result.y, 500 + 24 - 50); // center=524, y=524-50=474
    }

    #[test]
    fn panel_fractional_scale_125() {
        // 1920×1080 @ 1.25: widget 60×60 physical at (1828,510)
        let ws = (48.0_f64 * 1.25_f64).round() as u32; // 60
        let pos = position((0, 0), (1920, 1080), (ws, ws), 1.25).unwrap();
        let widget = (pos.x, pos.y, ws, ws);
        let pw = (200_f64 * 1.25).round() as u32; // 250
        let ph = (100_f64 * 1.25).round() as u32; // 125
        let result = panel_position((0, 0), (1920, 1080), widget, (pw, ph), 1.25).unwrap();
        // gap = round(8 * 1.25) = 10
        let expected_x = pos.x - 10 - pw as i32;
        assert_eq!(result.x, expected_x);
    }

    #[test]
    fn panel_clamped_to_top() {
        // Widget near top → panel y clamped to origin.y
        let widget = (1856_i32, 0_i32, 48_u32, 48_u32);
        let result = panel_position((0, 0), (1920, 1080), widget, (200, 400), 1.0).unwrap();
        assert_eq!(result.y, 0); // clamped to top
    }

    #[test]
    fn panel_clamped_to_bottom() {
        // Widget near bottom → panel y clamped so it doesn't exceed monitor
        let widget = (1856_i32, 1040_i32, 48_u32, 48_u32);
        let result = panel_position((0, 0), (1920, 1080), widget, (200, 400), 1.0).unwrap();
        assert_eq!(result.y, 1080 - 400); // clamped to bottom
    }

    #[test]
    fn panel_too_wide_for_monitor_error() {
        // Panel wider than monitor → Err
        assert!(
            panel_position((0, 0), (1920, 1080), (1856, 516, 48, 48), (2000, 100), 1.0).is_err()
        );
    }

    #[test]
    fn panel_no_space_left_error() {
        // Widget at x=0, gap=8, panel_w=100 → x would be negative relative to monitor
        assert!(panel_position((0, 0), (1920, 1080), (0, 516, 48, 48), (100, 100), 1.0).is_err());
    }

    #[test]
    fn panel_invalid_scale_error() {
        assert!(
            panel_position((0, 0), (1920, 1080), (1856, 516, 48, 48), (200, 100), 0.0).is_err()
        );
        assert!(panel_position(
            (0, 0),
            (1920, 1080),
            (1856, 516, 48, 48),
            (200, 100),
            f64::NAN
        )
        .is_err());
    }
}
