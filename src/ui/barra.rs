//! Barra de menus (uma por ecrã), registada como AppBar no topo.

use crate::geom::Rect;
use crate::monitors::Monitor;

/// Altura lógica da barra (px a 100%).
pub const ALTURA_LOGICA: f32 = 24.0;

use windows::core::{w, Result};
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE;
use windows_numerics::Vector2 as D2D_POINT_2F;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::UI::Shell::{
    SHAppBarMessage, ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, APPBARDATA,
};
use windows::Win32::UI::WindowsAndMessaging::WM_APP;

use super::janela::{grafico, pincel, tema_escuro, texto, Janela};

/// Mensagem de notificação da AppBar (ABN_*), enviada pelo Explorer à janela da barra.
pub const WM_APPBAR: u32 = WM_APP + 1;

pub struct Barra {
    pub monitor: Monitor,
    janela: Janela,
    fmt: IDWriteTextFormat,
    fmt_negrito: IDWriteTextFormat,
}

impl Barra {
    pub fn new(m: &Monitor) -> Result<Barra> {
        let janela = Janela::new(rect_barra(m), m.dpi)?;
        let g = grafico()?;
        let (fmt, fmt_negrito) = unsafe {
            let f = |peso| {
                g.dwrite.CreateTextFormat(
                    w!("Segoe UI Variable Text"), None, peso, DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL, 13.0, w!("pt-PT"),
                )
            };
            (f(DWRITE_FONT_WEIGHT_NORMAL)?, f(DWRITE_FONT_WEIGHT_SEMI_BOLD)?)
        };
        let mut b = Barra { monitor: m.clone(), janela, fmt, fmt_negrito };
        unsafe {
            let mut abd = b.dados_appbar();
            SHAppBarMessage(ABM_NEW, &mut abd);
        }
        b.posicionar();
        Ok(b)
    }

    pub fn hwnd(&self) -> HWND {
        self.janela.hwnd()
    }

    fn dados_appbar(&self) -> APPBARDATA {
        let r = rect_barra(&self.monitor);
        APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            hWnd: self.janela.hwnd(),
            uCallbackMessage: WM_APPBAR,
            uEdge: ABE_TOP,
            rc: RECT { left: r.left, top: r.top, right: r.right, bottom: r.bottom },
            lParam: LPARAM(0),
        }
    }

    /// Pede ao Explorer o espaço no topo do ecrã e move a janela para lá.
    pub fn posicionar(&mut self) {
        let alvo = rect_barra(&self.monitor);
        let mut abd = self.dados_appbar();
        unsafe {
            SHAppBarMessage(ABM_QUERYPOS, &mut abd);
            abd.rc.bottom = abd.rc.top + alvo.height();
            SHAppBarMessage(ABM_SETPOS, &mut abd);
        }
        let r = Rect { left: abd.rc.left, top: abd.rc.top, right: abd.rc.right, bottom: abd.rc.bottom };
        self.janela.set_rect(r, self.monitor.dpi);
    }

    /// O Explorer reiniciou e esqueceu as AppBars: registar de novo e reposicionar.
    pub fn reregistar(&mut self) {
        unsafe {
            let mut abd = self.dados_appbar();
            SHAppBarMessage(ABM_NEW, &mut abd);
        }
        self.posicionar();
    }

    /// O ecrã mudou (posição ou escala).
    pub fn atualizar_monitor(&mut self, m: &Monitor) {
        self.monitor = m.clone();
        self.posicionar();
    }

    pub fn desenhar(&mut self, app_ativa: &str, hora: &str) {
        let largura = self.monitor.rect.width() as f32 * 96.0 / self.monitor.dpi as f32;
        let (fmt, fmt_n) = (self.fmt.clone(), self.fmt_negrito.clone());
        let escuro = tema_escuro();
        let c = if escuro { 1.0 } else { 0.0 };
        let _ = self.janela.draw(|ctx| {
            let Ok(cor) = pincel(ctx, c, c, c, 0.92) else { return };
            let h = ALTURA_LOGICA;
            // Marca provisória do menu do sistema (o logótipo vem na Fase 3).
            unsafe {
                ctx.FillEllipse(
                    &D2D1_ELLIPSE { point: D2D_POINT_2F { x: 20.0, y: h / 2.0 }, radiusX: 5.5, radiusY: 5.5 },
                    &cor,
                );
            }
            texto(ctx, &fmt_n, app_ativa, D2D_RECT_F { left: 38.0, top: 0.0, right: 300.0, bottom: h }, &cor);
            texto(
                ctx, &fmt, hora,
                D2D_RECT_F { left: largura - 60.0, top: 0.0, right: largura - 12.0, bottom: h }, &cor,
            );
        });
    }
}

impl Drop for Barra {
    fn drop(&mut self) {
        unsafe {
            let mut abd = self.dados_appbar();
            SHAppBarMessage(ABM_REMOVE, &mut abd);
        }
    }
}

pub fn rect_barra(m: &Monitor) -> Rect {
    Rect {
        left: m.rect.left,
        top: m.rect.top,
        right: m.rect.right,
        bottom: m.rect.top + crate::geom::scale_px(ALTURA_LOGICA, m.dpi),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_da_barra_por_escala() {
        let m = Monitor {
            id: "A".into(),
            rect: Rect { left: 2560, top: 0, right: 4480, bottom: 1080 },
            work: Rect { left: 2560, top: 0, right: 4480, bottom: 1032 },
            dpi: 144,
            primary: false,
        };
        assert_eq!(rect_barra(&m), Rect { left: 2560, top: 0, right: 4480, bottom: 36 });
    }

    #[test]
    fn rect_da_barra_em_ecra_acima_do_principal() {
        let m = Monitor {
            id: "B".into(),
            rect: Rect { left: 314, top: -1080, right: 2234, bottom: 0 },
            work: Rect { left: 314, top: -1080, right: 2234, bottom: -48 },
            dpi: 96,
            primary: false,
        };
        assert_eq!(rect_barra(&m), Rect { left: 314, top: -1080, right: 2234, bottom: -1056 });
    }
}
