//! Dock: apps abertas, na faixa que a barra de tarefas (escondida) reserva em baixo de cada ecrã.

use crate::geom::{scale_px, Rect};
use crate::monitors::Monitor;

/// Altura lógica usada quando o ecrã não tem faixa reservada em baixo.
pub const ALTURA_SEM_FAIXA: f32 = 56.0;
/// Margem lógica entre ícones (e à volta deles).
pub const MARGEM: f32 = 8.0;

/// Altura física da Dock neste ecrã: a faixa reservada em baixo, ou 56 px lógicos.
pub fn altura_dock(m: &Monitor) -> i32 {
    let faixa = m.rect.bottom - m.work.bottom;
    if faixa > 0 {
        faixa
    } else {
        scale_px(ALTURA_SEM_FAIXA, m.dpi)
    }
}

fn margem(m: &Monitor) -> i32 {
    scale_px(MARGEM, m.dpi)
}

/// Lado físico de cada ícone.
pub fn px_icone_dock(m: &Monitor) -> i32 {
    altura_dock(m) - margem(m)
}

fn passo(m: &Monitor) -> i32 {
    px_icone_dock(m) + margem(m)
}

/// Retângulo físico da Dock com `n` apps, centrada em baixo do ecrã.
pub fn rect_dock(m: &Monitor, n: usize) -> Rect {
    let largura = n.max(1) as i32 * passo(m) + margem(m);
    let left = m.rect.left + (m.rect.width() - largura) / 2;
    Rect { left, top: m.rect.bottom - altura_dock(m), right: left + largura, bottom: m.rect.bottom }
}

/// Índice da app no ponto `x` (físico, relativo à janela da Dock).
pub fn app_no_ponto(m: &Monitor, n: usize, x: i32) -> Option<usize> {
    let x = x - margem(m) / 2;
    if x < 0 {
        return None;
    }
    let i = (x / passo(m)) as usize;
    (i < n).then_some(i)
}

use windows::core::{w, Result};
use windows::Win32::Foundation::{COLORREF, HWND};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::Vector2;

use super::barra::desenhar_bgra;
use super::janela::{criar_hwnd, pincel, tema_escuro, Janela};

pub struct Dock {
    pub monitor: Monitor,
    janela: Janela,
    n: usize,
}

impl Dock {
    pub fn new(m: &Monitor, icones: &[Option<Vec<u8>>]) -> Result<Dock> {
        let janela = Janela::com_cantos(rect_dock(m, icones.len()), m.dpi, true)?;
        let mut d = Dock { monitor: m.clone(), janela, n: icones.len() };
        d.desenhar(icones);
        Ok(d)
    }

    pub fn hwnd(&self) -> HWND {
        self.janela.hwnd()
    }

    pub fn app_no_ponto(&self, x: i32) -> Option<usize> {
        app_no_ponto(&self.monitor, self.n, x)
    }

    /// Nova lista de apps e/ou novo ecrã. `animar`: entra a deslizar de baixo (mudança de ecrã).
    pub fn atualizar(&mut self, m: &Monitor, icones: &[Option<Vec<u8>>], animar: bool) {
        self.monitor = m.clone();
        self.n = icones.len();
        self.janela.set_rect(rect_dock(m, self.n), m.dpi);
        self.desenhar(icones);
        if animar {
            self.janela.deslizar_de_baixo(altura_dock(m) as f32);
        }
    }

    pub fn mostrar(&self, sim: bool) {
        self.janela.mostrar(sim);
    }

    fn desenhar(&mut self, icones: &[Option<Vec<u8>>]) {
        let m = &self.monitor;
        let dip = |px: i32| px as f32 * 96.0 / m.dpi as f32;
        let (lado, marg, passo) = (dip(px_icone_dock(m)), dip(scale_px(MARGEM, m.dpi)), dip(px_icone_dock(m) + scale_px(MARGEM, m.dpi)));
        let px = px_icone_dock(m) as u32;
        let dpi = m.dpi as f32;
        let c = if tema_escuro() { 1.0 } else { 0.0 };
        let _ = self.janela.draw(|ctx| {
            let Ok(ponto) = pincel(ctx, c, c, c, 0.75) else { return };
            for (i, img) in icones.iter().enumerate() {
                let x = marg / 2.0 + i as f32 * passo + marg / 2.0;
                let dest = D2D_RECT_F { left: x, top: marg / 2.0 - 2.0, right: x + lado, bottom: marg / 2.0 - 2.0 + lado };
                if let Some(bgra) = img {
                    desenhar_bgra(ctx, bgra, px, dpi, &dest);
                }
                // Ponto por baixo: a app está aberta.
                unsafe {
                    ctx.FillEllipse(
                        &D2D1_ELLIPSE { point: Vector2 { x: x + lado / 2.0, y: dest.bottom + 2.5 }, radiusX: 1.6, radiusY: 1.6 },
                        &ponto,
                    );
                }
            }
        });
    }
}

/// Faixa invisível (2 px lógicos) na margem inferior de um ecrã sem a Dock: deteta o rato ali.
pub struct Margem {
    pub hwnd: HWND,
    pub monitor_id: String,
}

impl Margem {
    pub fn new(m: &Monitor) -> Result<Margem> {
        let alt = scale_px(2.0, m.dpi).max(1);
        let r = Rect { left: m.rect.left, top: m.rect.bottom - alt, right: m.rect.right, bottom: m.rect.bottom };
        let ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
        let hwnd = criar_hwnd(ex, WS_POPUP, r, w!("MacShell margem"))?;
        unsafe {
            // Quase transparente (alfa 1): invisível, mas recebe o rato.
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 1, LWA_ALPHA);
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        Ok(Margem { hwnd, monitor_id: m.id.clone() })
    }

    pub fn mostrar(&self, sim: bool) {
        unsafe {
            let _ = ShowWindow(self.hwnd, if sim { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
    }
}

impl Drop for Margem {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d1() -> Monitor {
        Monitor {
            id: "D1".into(),
            rect: Rect { left: 0, top: 0, right: 2560, bottom: 1440 },
            work: Rect { left: 0, top: 42, right: 2560, bottom: 1356 },
            dpi: 168,
            primary: true,
        }
    }

    #[test]
    fn dock_cabe_na_faixa_reservada() {
        let m = d1();
        assert_eq!(altura_dock(&m), 84);
        assert_eq!(px_icone_dock(&m), 70);
        // 3 apps: 3 × (70 + 14) + 14 = 266 de largura, centrada.
        assert_eq!(rect_dock(&m, 3), Rect { left: 1147, top: 1356, right: 1413, bottom: 1440 });
    }

    #[test]
    fn sem_faixa_usa_56_logicos() {
        let mut m = d1();
        m.work.bottom = 1440;
        assert_eq!(altura_dock(&m), 98);
    }

    #[test]
    fn dock_vazia_tem_largura_minima_de_uma_app() {
        assert_eq!(rect_dock(&d1(), 0).width(), rect_dock(&d1(), 1).width());
    }

    #[test]
    fn clique_por_app() {
        let m = d1();
        // margem 7, depois cada app ocupa 84.
        assert_eq!(app_no_ponto(&m, 3, 3), None);
        assert_eq!(app_no_ponto(&m, 3, 7), Some(0));
        assert_eq!(app_no_ponto(&m, 3, 7 + 84), Some(1));
        assert_eq!(app_no_ponto(&m, 3, 7 + 3 * 84), None);
    }
}
