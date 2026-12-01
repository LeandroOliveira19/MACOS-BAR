//! Geometria em píxeis físicos.

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }

    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }

    /// `o` cabe inteiramente dentro de `self`.
    pub fn contains_rect(&self, o: &Rect) -> bool {
        self.left <= o.left && self.top <= o.top && self.right >= o.right && self.bottom >= o.bottom
    }

    /// Margens direita e inferior exclusivas (convenção do Windows).
    pub fn contains_point(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

/// Converte píxeis lógicos (100% = 96 dpi) em físicos, arredondando.
pub fn scale_px(logical: f32, dpi: u32) -> i32 {
    (logical * dpi as f32 / 96.0).round() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_125_e_150() {
        assert_eq!(scale_px(24.0, 120), 30);
        assert_eq!(scale_px(24.0, 144), 36);
    }

    #[test]
    fn contem_janela_maior_que_monitor() {
        let m = Rect { left: 0, top: 0, right: 2560, bottom: 1440 };
        assert!(Rect { left: -8, top: -8, right: 2568, bottom: 1448 }.contains_rect(&m));
        assert!(!Rect { left: 0, top: 0, right: 2560, bottom: 1400 }.contains_rect(&m));
    }

    #[test]
    fn ponto_dentro_exclui_margem_direita() {
        let r = Rect { left: 0, top: 0, right: 100, bottom: 50 };
        assert!(r.contains_point(0, 0));
        assert!(!r.contains_point(100, 10));
        assert_eq!((r.width(), r.height()), (100, 50));
    }
}
