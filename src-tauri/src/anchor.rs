use tauri::{PhysicalPosition, WebviewWindow};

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

pub fn apply(window: &WebviewWindow) -> Result<PhysicalPosition<i32>, String> {
    if window.is_fullscreen().map_err(|e| e.to_string())? {
        return Err("Não ancorar a janela durante a captura em tela cheia".into());
    }
    let monitor = window
        .primary_monitor()
        .map_err(|e| e.to_string())?
        .or(window.current_monitor().map_err(|e| e.to_string())?)
        .ok_or("Não foi possível identificar o monitor")?;
    let origin = monitor.position();
    let size = monitor.size();
    let outer = window.outer_size().map_err(|e| e.to_string())?;
    let target = position(
        (origin.x, origin.y),
        (size.width, size.height),
        (outer.width, outer.height),
        monitor.scale_factor(),
    )?;
    window.set_position(target).map_err(|e| e.to_string())?;
    Ok(target)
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
}
