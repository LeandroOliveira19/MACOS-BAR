//! Janela base: DirectComposition + Direct2D sobre uma swap chain de composição,
//! com o backdrop (vidro) do próprio DWM por baixo. Desenha só quando algo muda.

use std::cell::RefCell;
use std::sync::OnceLock;

use windows::core::{w, Interface, Result, PCWSTR};
use windows::Win32::Foundation::{HMODULE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::geom::Rect;

/// Recursos gráficos partilhados por todas as janelas (um só dispositivo).
pub struct Grafico {
    pub d3d: ID3D11Device,
    pub fabrica_dxgi: IDXGIFactory2,
    pub d2d: ID2D1Device,
    pub dcomp: IDCompositionDevice,
    pub dwrite: IDWriteFactory,
}

thread_local! {
    static GRAFICO: RefCell<Option<std::rc::Rc<Grafico>>> = const { RefCell::new(None) };
}

pub fn grafico() -> Result<std::rc::Rc<Grafico>> {
    GRAFICO.with(|g| {
        if let Some(x) = g.borrow().as_ref() {
            return Ok(x.clone());
        }
        let novo = std::rc::Rc::new(unsafe { criar_grafico()? });
        *g.borrow_mut() = Some(novo.clone());
        Ok(novo)
    })
}

unsafe fn criar_grafico() -> Result<Grafico> {
    let mut d3d = None;
    D3D11CreateDevice(
        None,
        D3D_DRIVER_TYPE_HARDWARE,
        HMODULE::default(),
        D3D11_CREATE_DEVICE_BGRA_SUPPORT,
        None,
        D3D11_SDK_VERSION,
        Some(&mut d3d),
        None,
        None,
    )?;
    let d3d: ID3D11Device = d3d.unwrap();
    let dxgi_dev: IDXGIDevice = d3d.cast()?;
    let fabrica_dxgi: IDXGIFactory2 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))?;
    let fabrica_d2d: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
    let d2d = fabrica_d2d.CreateDevice(&dxgi_dev)?;
    let dcomp: IDCompositionDevice = DCompositionCreateDevice(&dxgi_dev)?;
    let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
    Ok(Grafico { d3d, fabrica_dxgi, d2d, dcomp, dwrite })
}

/// Tratador único de mensagens das janelas do MacShell (definido pela aplicação).
pub type Tratador = fn(HWND, u32, WPARAM, LPARAM) -> Option<LRESULT>;
static TRATADOR: OnceLock<Tratador> = OnceLock::new();

pub fn definir_tratador(t: Tratador) {
    let _ = TRATADOR.set(t);
}

unsafe extern "system" fn proc_janela(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if let Some(t) = TRATADOR.get() {
        if let Some(r) = t(h, m, w, l) {
            return r;
        }
    }
    DefWindowProcW(h, m, w, l)
}

const CLASSE: PCWSTR = w!("MacShellJanela");

fn registar_classe() {
    static FEITO: OnceLock<()> = OnceLock::new();
    FEITO.get_or_init(|| unsafe {
        let inst = GetModuleHandleW(None).unwrap_or_default();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(proc_janela),
            hInstance: inst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: CLASSE,
            ..Default::default()
        };
        RegisterClassExW(&wc);
    });
}

/// Cria uma janela da classe do MacShell (sem conteúdo gráfico).
pub fn criar_hwnd(ex: WINDOW_EX_STYLE, estilo: WINDOW_STYLE, r: Rect, titulo: PCWSTR) -> Result<HWND> {
    registar_classe();
    unsafe {
        let inst = GetModuleHandleW(None)?;
        CreateWindowExW(
            ex, CLASSE, titulo, estilo, r.left, r.top, r.width(), r.height(),
            None, None, Some(inst.into()), None,
        )
    }
}

/// Lê o tema do Windows (apps em modo escuro).
pub fn tema_escuro() -> bool {
    use windows::Win32::System::Registry::*;
    let mut v: u32 = 1;
    let mut n = 4u32;
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut v as *mut u32 as *mut _),
            Some(&mut n),
        )
    };
    r.is_ok() && v == 0
}

pub struct Janela {
    hwnd: HWND,
    swap: IDXGISwapChain1,
    ctx: ID2D1DeviceContext,
    _alvo: IDCompositionTarget,
    visual: IDCompositionVisual,
    dpi: u32,
}

impl Janela {
    pub fn new(r: Rect, dpi: u32) -> Result<Janela> {
        Self::com_cantos(r, dpi, false)
    }

    /// `arredondar`: cantos arredondados do Windows 11 (para a Dock e painéis).
    pub fn com_cantos(r: Rect, dpi: u32, arredondar: bool) -> Result<Janela> {
        let g = grafico()?;
        let ex = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP;
        let hwnd = criar_hwnd(ex, WS_POPUP, r, w!("MacShell"))?;
        unsafe {
            aplicar_vidro(hwnd);
            if arredondar {
                let canto = DWMWCP_ROUND;
                let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &canto as *const _ as _, 4);
            }
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: r.width().max(1) as u32,
                Height: r.height().max(1) as u32,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                ..Default::default()
            };
            let swap = g.fabrica_dxgi.CreateSwapChainForComposition(&g.d3d, &desc, None)?;
            let ctx = g.d2d.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let alvo = g.dcomp.CreateTargetForHwnd(hwnd, true)?;
            let visual = g.dcomp.CreateVisual()?;
            visual.SetContent(&swap)?;
            alvo.SetRoot(&visual)?;
            g.dcomp.Commit()?;
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            Ok(Janela { hwnd, swap, ctx, _alvo: alvo, visual, dpi })
        }
    }

    /// Entra a deslizar de baixo (`altura` px físicos) em 180 ms, com abrandamento no fim.
    /// A animação corre no compositor do Windows: não ocupa o thread da interface.
    pub fn deslizar_de_baixo(&self, altura: f32) {
        const T: f64 = 0.18;
        let t = T as f32;
        unsafe {
            let Ok(g) = grafico() else { return };
            let Ok(a) = g.dcomp.CreateAnimation() else { return };
            // v(t) = h·(1 − t/T)³
            let _ = a.AddCubic(0.0, altura, -3.0 * altura / t, 3.0 * altura / (t * t), -altura / (t * t * t));
            let _ = a.End(T, 0.0);
            let _ = self.visual.SetOffsetY(&a);
            let _ = g.dcomp.Commit();
        }
    }

    pub fn mostrar(&self, sim: bool) {
        unsafe {
            let _ = ShowWindow(self.hwnd, if sim { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn dpi(&self) -> u32 {
        self.dpi
    }

    pub fn set_rect(&mut self, r: Rect, dpi: u32) {
        self.dpi = dpi;
        unsafe {
            let _ = SetWindowPos(
                self.hwnd, Some(HWND_TOPMOST), r.left, r.top, r.width(), r.height(),
                SWP_NOACTIVATE,
            );
            self.ctx.SetTarget(None);
            let _ = self.swap.ResizeBuffers(
                0, r.width().max(1) as u32, r.height().max(1) as u32, DXGI_FORMAT_UNKNOWN,
                DXGI_SWAP_CHAIN_FLAG(0),
            );
        }
    }

    /// Desenha um frame. Coordenadas em DIPs (a escala do ecrã é aplicada pelo D2D).
    pub fn draw(&mut self, f: impl FnOnce(&ID2D1DeviceContext)) -> Result<()> {
        unsafe {
            let surf: IDXGISurface = self.swap.GetBuffer(0)?;
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: self.dpi as f32,
                dpiY: self.dpi as f32,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            };
            let bmp = self.ctx.CreateBitmapFromDxgiSurface(&surf, Some(&props))?;
            self.ctx.SetTarget(&bmp);
            self.ctx.SetDpi(self.dpi as f32, self.dpi as f32);
            self.ctx.BeginDraw();
            self.ctx.Clear(Some(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }));
            f(&self.ctx);
            let fim = self.ctx.EndDraw(None, None);
            self.ctx.SetTarget(None);
            let r = fim.and_then(|_| self.swap.Present(1, DXGI_PRESENT(0)).ok());
            if let Err(e) = &r {
                if e_perda_de_dispositivo(e.code().0) {
                    PERDA.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            }
            r
        }
    }
}

impl Drop for Janela {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

/// Vidro desfocado por baixo da janela, sem cantos arredondados, tema do sistema.
///
/// O backdrop documentado do DWM (`DWMWA_SYSTEMBACKDROP_TYPE`) fica sólido em janelas inativas, e as
/// nossas nunca ficam ativas (`WS_EX_NOACTIVATE`). Por isso usa-se o acrílico da política de "accent"
/// (`SetWindowCompositionAttribute`, função não documentada do user32, o mesmo mecanismo usado pela
/// barra de tarefas). Corre no nosso processo; não mexe em nenhum outro.
unsafe fn aplicar_vidro(hwnd: HWND) {
    let escuro = tema_escuro();
    let e: i32 = escuro as i32;
    let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &e as *const _ as _, 4);
    let canto = DWMWCP_DONOTROUND;
    let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &canto as *const _ as _, 4);
    // Tinta AABBGGRR por cima do desfoque.
    let tinta: u32 = if escuro { 0x6E1E1E1E } else { 0x8CF0F0F0 };
    if !acrilico(hwnd, tinta) {
        // Alternativa: backdrop documentado (pode ficar sólido em janelas inativas).
        let m = MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &m);
        let fundo = DWMSBT_TRANSIENTWINDOW;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, &fundo as *const _ as _, 4);
    }
}

#[repr(C)]
struct AccentPolicy {
    estado: u32,
    flags: u32,
    cor: u32,
    animacao: u32,
}

#[repr(C)]
struct DadosComposicao {
    atributo: u32,
    dados: *mut core::ffi::c_void,
    tamanho: usize,
}

const ACCENT_ENABLE_ACRYLICBLURBEHIND: u32 = 4;
const WCA_ACCENT_POLICY: u32 = 19;

unsafe fn acrilico(hwnd: HWND, tinta: u32) -> bool {
    use windows::core::s;
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    type Fn = unsafe extern "system" fn(HWND, *mut DadosComposicao) -> i32;
    let Ok(user32) = LoadLibraryW(w!("user32.dll")) else { return false };
    let Some(f) = GetProcAddress(user32, s!("SetWindowCompositionAttribute")) else { return false };
    let f: Fn = std::mem::transmute(f);
    let mut p = AccentPolicy { estado: ACCENT_ENABLE_ACRYLICBLURBEHIND, flags: 0, cor: tinta, animacao: 0 };
    let mut d = DadosComposicao {
        atributo: WCA_ACCENT_POLICY,
        dados: &mut p as *mut _ as _,
        tamanho: std::mem::size_of::<AccentPolicy>(),
    };
    f(hwnd, &mut d) != 0
}

/// O erro significa que a GPU foi reiniciada (TDR, atualização do driver) e os recursos têm de ser
/// recriados?
static PERDA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Houve perda do dispositivo gráfico desde a última chamada? (Limpa o aviso.)
pub fn dispositivo_perdido() -> bool {
    PERDA.swap(false, std::sync::atomic::Ordering::Relaxed)
}

/// Esquece os recursos gráficos partilhados; os próximos são criados de novo.
/// Só depois de destruir todas as `Janela`s que os usavam.
pub fn reiniciar_grafico() {
    GRAFICO.with(|g| *g.borrow_mut() = None);
}

pub fn e_perda_de_dispositivo(codigo: i32) -> bool {
    const RECREATE_TARGET: u32 = 0x8899_000C;
    const DEVICE_REMOVED: u32 = 0x887A_0005;
    const DEVICE_RESET: u32 = 0x887A_0007;
    matches!(codigo as u32, RECREATE_TARGET | DEVICE_REMOVED | DEVICE_RESET)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconhece_perda_de_dispositivo() {
        assert!(e_perda_de_dispositivo(0x8899000Cu32 as i32)); // D2DERR_RECREATE_TARGET
        assert!(e_perda_de_dispositivo(0x887A0005u32 as i32)); // DXGI_ERROR_DEVICE_REMOVED
        assert!(e_perda_de_dispositivo(0x887A0007u32 as i32)); // DXGI_ERROR_DEVICE_RESET
        assert!(!e_perda_de_dispositivo(0x80070057u32 as i32)); // E_INVALIDARG
        assert!(!e_perda_de_dispositivo(0));
    }
}

/// Pincel sólido (cor RGBA 0–1).
pub fn pincel(ctx: &ID2D1DeviceContext, r: f32, g: f32, b: f32, a: f32) -> Result<ID2D1SolidColorBrush> {
    unsafe { ctx.CreateSolidColorBrush(&D2D1_COLOR_F { r, g, b, a }, None) }
}

/// Escreve texto numa caixa (DIPs), alinhado verticalmente ao centro.
pub fn texto(
    ctx: &ID2D1DeviceContext,
    fmt: &IDWriteTextFormat,
    s: &str,
    caixa: D2D_RECT_F,
    cor: &ID2D1SolidColorBrush,
) {
    let v: Vec<u16> = s.encode_utf16().collect();
    unsafe {
        let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
        ctx.DrawText(
            &v, fmt, &caixa, cor, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL,
        );
    }
}
