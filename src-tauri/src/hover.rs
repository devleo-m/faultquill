#[derive(Clone, Copy, Debug)]
pub struct Bounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Bounds {
    fn right(self) -> f64 {
        self.x + self.width
    }
    fn bottom(self) -> f64 {
        self.y + self.height
    }
    fn contains(self, p: (f64, f64)) -> bool {
        self.width > 0.0
            && self.height > 0.0
            && p.0 >= self.x
            && p.0 < self.right()
            && p.1 >= self.y
            && p.1 < self.bottom()
    }
}

pub fn contains_menu_region(widget: Bounds, panel: Bounds, p: (f64, f64)) -> bool {
    if !p.0.is_finite() || !p.1.is_finite() {
        return false;
    }
    if widget.contains(p) || panel.contains(p) {
        return true;
    }
    let top = widget.y.max(panel.y);
    let bottom = widget.bottom().min(panel.bottom());
    let corridor = Bounds {
        x: panel.right(),
        y: top,
        width: widget.x - panel.right(),
        height: bottom - top,
    };
    corridor.contains(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn widget() -> Bounds {
        Bounds {
            x: 1800.0,
            y: 500.0,
            width: 48.0,
            height: 48.0,
        }
    }
    fn panel() -> Bounds {
        // panel right = 1792; gap to widget.x = 8
        Bounds {
            x: 1600.0,
            y: 490.0,
            width: 192.0,
            height: 120.0,
        }
    }

    #[test]
    fn interior_widget() {
        assert!(contains_menu_region(widget(), panel(), (1820.0, 520.0)));
    }

    #[test]
    fn interior_panel() {
        assert!(contains_menu_region(widget(), panel(), (1700.0, 510.0)));
    }

    #[test]
    fn corridor_between() {
        // x in [1792, 1800), y overlap [500, 548)
        assert!(contains_menu_region(widget(), panel(), (1795.0, 520.0)));
    }

    #[test]
    fn outside_above() {
        assert!(!contains_menu_region(widget(), panel(), (1700.0, 450.0)));
    }

    #[test]
    fn outside_below() {
        assert!(!contains_menu_region(widget(), panel(), (1700.0, 620.0)));
    }

    #[test]
    fn outside_left() {
        assert!(!contains_menu_region(widget(), panel(), (1580.0, 520.0)));
    }

    #[test]
    fn outside_right_of_widget() {
        assert!(!contains_menu_region(widget(), panel(), (1860.0, 520.0)));
    }

    #[test]
    fn corridor_outside_y_overlap() {
        // In corridor x range but outside y overlap
        assert!(!contains_menu_region(widget(), panel(), (1795.0, 450.0)));
    }

    #[test]
    fn widget_top_edge() {
        assert!(contains_menu_region(widget(), panel(), (1801.0, 500.0)));
    }

    #[test]
    fn widget_bottom_edge_exclusive() {
        assert!(!contains_menu_region(widget(), panel(), (1801.0, 548.0)));
    }

    #[test]
    fn scale_125_percent() {
        let w = Bounds {
            x: 2250.0,
            y: 625.0,
            width: 60.0,
            height: 60.0,
        };
        // panel right = 2240, widget x = 2250 → corridor width = 10
        let p = Bounds {
            x: 2000.0,
            y: 612.0,
            width: 240.0,
            height: 150.0,
        };
        assert!(contains_menu_region(w, p, (2245.0, 650.0)));
        assert!(!contains_menu_region(w, p, (2245.0, 600.0)));
    }

    #[test]
    fn scale_200_percent() {
        let w = Bounds {
            x: 3600.0,
            y: 1000.0,
            width: 96.0,
            height: 96.0,
        };
        // panel right = 3584, widget x = 3600 → corridor width = 16
        let p = Bounds {
            x: 3200.0,
            y: 980.0,
            width: 384.0,
            height: 240.0,
        };
        assert!(contains_menu_region(w, p, (3590.0, 1020.0)));
        assert!(!contains_menu_region(w, p, (3590.0, 970.0)));
    }

    #[test]
    fn non_finite_coordinates() {
        assert!(!contains_menu_region(widget(), panel(), (f64::NAN, 520.0)));
        assert!(!contains_menu_region(
            widget(),
            panel(),
            (1700.0, f64::INFINITY)
        ));
        assert!(!contains_menu_region(
            widget(),
            panel(),
            (f64::NEG_INFINITY, 520.0)
        ));
    }

    #[test]
    fn negative_origin() {
        let w = Bounds {
            x: -100.0,
            y: 200.0,
            width: 48.0,
            height: 48.0,
        };
        // panel right = -108, widget x = -100 → corridor width = 8
        let p = Bounds {
            x: -300.0,
            y: 190.0,
            width: 192.0,
            height: 100.0,
        };
        assert!(contains_menu_region(w, p, (-105.0, 220.0)));
        assert!(!contains_menu_region(w, p, (-50.0, 220.0)));
    }
}
