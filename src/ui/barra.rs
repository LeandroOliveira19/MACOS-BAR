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
    zonas: Vec<(f32, f32, Zona)>,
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
        let mut b = Barra { monitor: m.clone(), janela, fmt, fmt_negrito, zonas: Vec::new() };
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

    /// Esconder/mostrar (ecrã ocupado por um jogo ou vídeo em ecrã inteiro). Nunca ativa a janela.
    pub fn mostrar(&self, sim: bool) {
        self.janela.mostrar(sim);
    }

    /// O ecrã mudou (posição ou escala).
    pub fn atualizar_monitor(&mut self, m: &Monitor) {
        self.monitor = m.clone();
        self.posicionar();
    }

    fn largura_dip(&self) -> f32 {
        self.monitor.rect.width() as f32 * 96.0 / self.monitor.dpi as f32
    }

    /// Tamanho em píxeis físicos dos ícones neste ecrã.
    pub fn px_icone(&self) -> i32 {
        crate::geom::scale_px(ICONE, self.monitor.dpi)
    }

    /// `icones`: BGRA pré-multiplicado de `px_icone()`², o primeiro fica mais à direita.
    pub fn desenhar(&mut self, app_ativa: &str, hora: &str, icones: &[Option<Vec<u8>>], seta: bool) {
        let largura = self.largura_dip();
        self.zonas = zonas_direita(largura, icones.len(), seta);
        let zonas = self.zonas.clone();
        let px = self.px_icone() as u32;
        let dpi = self.monitor.dpi as f32;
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
                D2D_RECT_F { left: largura - LARGURA_RELOGIO, top: 0.0, right: largura - 12.0, bottom: h }, &cor,
            );
            for (x0, x1, z) in &zonas {
                match z {
                    Zona::Icone(i) => {
                        if let Some(Some(bgra)) = icones.get(*i) {
                            let cx = (x0 + x1) / 2.0;
                            let dest = D2D_RECT_F {
                                left: cx - ICONE / 2.0,
                                top: (h - ICONE) / 2.0,
                                right: cx + ICONE / 2.0,
                                bottom: (h + ICONE) / 2.0,
                            };
                            desenhar_bgra(ctx, bgra, px, dpi, &dest);
                        }
                    }
                    Zona::Seta => {
                        texto(ctx, &fmt_n, "‹", D2D_RECT_F { left: *x0 + 4.0, top: 0.0, right: *x1, bottom: h }, &cor);
                    }
                }
            }
        });
    }

    /// Zona no ponto `x` (píxeis físicos, relativo à janela da barra).
    pub fn zona_no_ponto(&self, x_cliente: i32) -> Option<Zona> {
        zona_em(&self.zonas, x_cliente as f32 * 96.0 / self.monitor.dpi as f32)
    }

    /// Centro de uma zona em coordenadas de ecrã (físicas).
    pub fn centro_ecra(&self, z: Zona) -> (i32, i32) {
        let r = rect_barra(&self.monitor);
        let (a, b) = self.zonas.iter().find(|(_, _, x)| *x == z).map(|(a, b, _)| (*a, *b)).unwrap_or((0.0, 0.0));
        let cx = r.left + crate::geom::scale_px((a + b) / 2.0, self.monitor.dpi);
        (cx, (r.top + r.bottom) / 2)
    }
}

/// Desenha um bitmap BGRA pré-multiplicado de `px`×`px` no retângulo `dest` (DIPs).
pub fn desenhar_bgra(
    ctx: &windows::Win32::Graphics::Direct2D::ID2D1DeviceContext,
    bgra: &[u8],
    px: u32,
    dpi: f32,
    dest: &D2D_RECT_F,
) {
    use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT, D2D_SIZE_U};
    use windows::Win32::Graphics::Direct2D::{
        D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_PROPERTIES1, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
    };
    use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
    if bgra.len() != (px * px * 4) as usize {
        return;
    }
    let props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
        dpiX: dpi,
        dpiY: dpi,
        bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
        ..Default::default()
    };
    unsafe {
        if let Ok(bmp) = ctx.CreateBitmap(
            D2D_SIZE_U { width: px, height: px },
            Some(bgra.as_ptr() as _),
            px * 4,
            &props,
        ) {
            ctx.DrawBitmap(&bmp, Some(dest), 1.0, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None);
        }
    }
}

/// Painel que a seta abre, com os ícones que não estão à vista. Fica por baixo da seta.
pub struct Painel {
    janela: Janela,
    pub monitor: Monitor,
    zonas: Vec<(f32, f32, Zona)>,
    origem: Rect,
}

impl Painel {
    pub fn new(m: &Monitor, x_seta: i32, icones: &[Option<Vec<u8>>]) -> Result<Painel> {
        let n = icones.len().max(1) as f32;
        let largura = crate::geom::scale_px(n * PASSO_ICONE + 12.0, m.dpi);
        let altura = crate::geom::scale_px(PASSO_ICONE + 12.0, m.dpi);
        let topo = rect_barra(m).bottom + crate::geom::scale_px(4.0, m.dpi);
        let left = (x_seta - largura / 2).clamp(m.rect.left, m.rect.right - largura);
        let origem = Rect { left, top: topo, right: left + largura, bottom: topo + altura };
        let mut janela = Janela::new(origem, m.dpi)?;
        let zonas: Vec<(f32, f32, Zona)> = (0..icones.len())
            .map(|i| (6.0 + i as f32 * PASSO_ICONE, 6.0 + (i + 1) as f32 * PASSO_ICONE, Zona::Icone(i)))
            .collect();
        let px = crate::geom::scale_px(ICONE, m.dpi) as u32;
        let dpi = m.dpi as f32;
        let z2 = zonas.clone();
        let _ = janela.draw(|ctx| {
            for (x0, x1, z) in &z2 {
                if let Zona::Icone(i) = z {
                    if let Some(Some(bgra)) = icones.get(*i) {
                        let cx = (x0 + x1) / 2.0;
                        let cy = 6.0 + PASSO_ICONE / 2.0;
                        let dest = D2D_RECT_F {
                            left: cx - ICONE / 2.0,
                            top: cy - ICONE / 2.0,
                            right: cx + ICONE / 2.0,
                            bottom: cy + ICONE / 2.0,
                        };
                        desenhar_bgra(ctx, bgra, px, dpi, &dest);
                    }
                }
            }
        });
        Ok(Painel { janela, monitor: m.clone(), zonas, origem })
    }

    pub fn hwnd(&self) -> HWND {
        self.janela.hwnd()
    }

    pub fn zona_no_ponto(&self, x_cliente: i32) -> Option<Zona> {
        zona_em(&self.zonas, x_cliente as f32 * 96.0 / self.monitor.dpi as f32)
    }

    pub fn centro_ecra(&self, z: Zona) -> (i32, i32) {
        let (a, b) = self.zonas.iter().find(|(_, _, x)| *x == z).map(|(a, b, _)| (*a, *b)).unwrap_or((0.0, 0.0));
        (
            self.origem.left + crate::geom::scale_px((a + b) / 2.0, self.monitor.dpi),
            (self.origem.top + self.origem.bottom) / 2,
        )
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

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Zona {
    Icone(usize),
    Seta,
}

/// Largura reservada ao relógio à direita (DIPs) e espaço entre relógio e ícones.
pub const LARGURA_RELOGIO: f32 = 60.0;
pub const ICONE: f32 = 16.0;
pub const PASSO_ICONE: f32 = 22.0;
pub const LARGURA_SETA: f32 = 16.0;

/// Zonas clicáveis à direita da barra, em DIPs: ícone 0 é o mais à direita; a seta fica à esquerda.
pub fn zonas_direita(largura: f32, n_icones: usize, seta: bool) -> Vec<(f32, f32, Zona)> {
    let inicio = largura - LARGURA_RELOGIO - 8.0;
    let mut v: Vec<(f32, f32, Zona)> = (0..n_icones)
        .map(|i| (inicio - (i + 1) as f32 * PASSO_ICONE, inicio - i as f32 * PASSO_ICONE, Zona::Icone(i)))
        .collect();
    if seta {
        let fim = inicio - n_icones as f32 * PASSO_ICONE;
        v.push((fim - LARGURA_SETA, fim, Zona::Seta));
    }
    v
}

pub fn zona_em(zonas: &[(f32, f32, Zona)], x: f32) -> Option<Zona> {
    zonas.iter().find(|(a, b, _)| x >= *a && x < *b).map(|(_, _, z)| *z)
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
    fn zonas_da_direita_para_a_esquerda() {
        // Barra de 1000 DIPs; relógio ocupa [940, 988]; ícones de 22 DIPs a partir de 932 para a esquerda.
        let z = zonas_direita(1000.0, 2, true);
        assert_eq!(z, vec![(910.0, 932.0, Zona::Icone(0)), (888.0, 910.0, Zona::Icone(1)), (872.0, 888.0, Zona::Seta)]);
        assert_eq!(zona_em(&z, 900.0), Some(Zona::Icone(1)));
        assert_eq!(zona_em(&z, 880.0), Some(Zona::Seta));
        assert_eq!(zona_em(&z, 950.0), None);
    }

    #[test]
    fn sem_icones_escondidos_nao_ha_seta() {
        assert_eq!(zonas_direita(1000.0, 0, false), vec![]);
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
