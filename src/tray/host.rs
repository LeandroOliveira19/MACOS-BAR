//! Área de notificação própria: uma janela da classe `Shell_TrayWnd` acima da do Explorer na ordem Z,
//! para que `Shell_NotifyIcon` das apps a encontre primeiro. Cada mensagem é registada na nossa lista
//! e reencaminhada para o Explorer (que continua a funcionar como antes). Corre num thread próprio:
//! a interface nunca espera pelo Explorer.
//!
//! Nada é injetado noutros processos: só recebemos mensagens que as apps já enviam.

use std::cell::Cell;
use std::sync::{Arc, Mutex, OnceLock};

use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::*;

use super::modelo::ListaTray;
use super::protocolo::{descodificar, DadosIcone, MsgTray};
use crate::medicoes::log;

/// Enviada à janela principal quando a lista de ícones muda.
pub const WM_TRAY_MUDOU: u32 = WM_APP + 10;

const ID_REDIFUNDIR: usize = 1;

struct Partilhado {
    lista: Arc<Mutex<ListaTray>>,
    ui: isize,
}

static PARTILHADO: OnceLock<Partilhado> = OnceLock::new();

thread_local! {
    static NOSSA: Cell<isize> = const { Cell::new(0) };
    static IGNORAR_DIFUSAO: Cell<bool> = const { Cell::new(false) };
}

fn msg_taskbar_created() -> u32 {
    static M: OnceLock<u32> = OnceLock::new();
    *M.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}

/// A `Shell_TrayWnd` do Explorer (a que não é nossa).
fn tray_do_explorer() -> Option<HWND> {
    let nossa = NOSSA.with(|n| n.get());
    let mut depois: Option<HWND> = None;
    unsafe {
        while let Ok(h) = FindWindowExW(None, depois, w!("Shell_TrayWnd"), None) {
            if h.is_invalid() {
                return None;
            }
            // Só a do explorer.exe (outra instância do MacShell também teria uma Shell_TrayWnd).
            if h.0 as isize != nossa && crate::taskbar::e_do_explorer(&crate::janelas::exe_da_janela(h)) {
                return Some(h);
            }
            depois = Some(h);
        }
    }
    None
}

/// Arranca o thread da área de notificação. As mudanças chegam a `ui` como `WM_TRAY_MUDOU`.
pub fn iniciar(ui: HWND) -> Arc<Mutex<ListaTray>> {
    let lista = Arc::new(Mutex::new(ListaTray::default()));
    let _ = PARTILHADO.set(Partilhado { lista: lista.clone(), ui: ui.0 as isize });
    std::thread::spawn(|| unsafe { correr() });
    lista
}

unsafe fn correr() {
    let inst = GetModuleHandleW(None).unwrap_or_default();
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(proc_tray),
        hInstance: inst.into(),
        lpszClassName: w!("Shell_TrayWnd"),
        ..Default::default()
    };
    RegisterClassExW(&wc);
    let Ok(h) = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
        w!("Shell_TrayWnd"),
        w!(""),
        WS_POPUP,
        0, 0, 0, 0,
        None, None, Some(inst.into()), None,
    ) else {
        log("tray: não foi possível criar a janela");
        return;
    };
    NOSSA.with(|n| n.set(h.0 as isize));
    let _ = msg_taskbar_created();
    subir_e_difundir(h);
    log("tray: janela criada e TaskbarCreated difundido");

    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
        DispatchMessageW(&msg);
    }
}

/// Fica à frente da janela do Explorer na ordem Z e pede às apps que voltem a registar os ícones.
unsafe fn subir_e_difundir(h: HWND) {
    let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    IGNORAR_DIFUSAO.with(|f| f.set(true));
    let _ = SendNotifyMessageW(HWND_BROADCAST, msg_taskbar_created(), WPARAM(0), LPARAM(0));
}

fn avisar_ui() {
    if let Some(p) = PARTILHADO.get() {
        unsafe {
            let _ = PostMessageW(Some(HWND(p.ui as _)), WM_TRAY_MUDOU, WPARAM(0), LPARAM(0));
        }
    }
}

unsafe extern "system" fn proc_tray(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == msg_taskbar_created() && m != 0 {
        if IGNORAR_DIFUSAO.with(|f| f.replace(false)) {
            return LRESULT(0); // a nossa própria difusão
        }
        // O Explorer reiniciou e criou uma Shell_TrayWnd nova, à nossa frente: voltar a subir.
        log("tray: TaskbarCreated do Explorer");
        SetTimer(Some(h), ID_REDIFUNDIR, 1000, None);
        return LRESULT(0);
    }
    match m {
        WM_TIMER if w.0 == ID_REDIFUNDIR => {
            let _ = KillTimer(Some(h), ID_REDIFUNDIR);
            subir_e_difundir(h);
            LRESULT(0)
        }
        WM_COPYDATA => {
            if l.0 == 0 {
                return LRESULT(0);
            }
            let cds = &*(l.0 as *const COPYDATASTRUCT);
            let bytes = if cds.lpData.is_null() || cds.cbData == 0 {
                &[][..]
            } else {
                std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize)
            };
            if let Ok(MsgTray::Icone { cmd, dados }) = descodificar(cds.dwData, bytes) {
                let mudou = PARTILHADO
                    .get()
                    .and_then(|p| p.lista.lock().ok().map(|mut g| g.aplicar(cmd, dados)))
                    .unwrap_or(false);
                if mudou {
                    avisar_ui();
                }
            }
            // Reencaminhar ao Explorer e devolver a resposta dele (inclui AppBars e posições).
            let mut res: usize = 0;
            let ok = match tray_do_explorer() {
                Some(exp) => {
                    SendMessageTimeoutW(exp, WM_COPYDATA, w, l, SMTO_ABORTIFHUNG, 1000, Some(&mut res)).0 != 0
                }
                None => false,
            };
            if ok {
                LRESULT(res as isize)
            } else if cds.dwData == 1 {
                LRESULT(1)
            } else {
                LRESULT(0)
            }
        }
        // Outros pedidos à barra de tarefas (ex.: minimizar tudo): passam ao Explorer.
        WM_COMMAND | WM_USER..=0x7FFF => {
            if let Some(exp) = tray_do_explorer() {
                let _ = PostMessageW(Some(exp), m, w, l);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}

/// Handle de 32 bits (como vem nas mensagens) → handle nativo (com extensão de sinal).
pub fn hwnd_de(v: u32) -> HWND {
    HWND(v as i32 as isize as _)
}

pub fn hicon_de(v: u32) -> HICON {
    HICON(v as i32 as isize as _)
}

pub fn janela_viva(v: u32) -> bool {
    unsafe { IsWindow(Some(hwnd_de(v))).as_bool() }
}

/// Caminho do executável dono da janela do ícone.
pub fn exe_do_icone(d: &DadosIcone) -> Option<String> {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd_de(d.hwnd), Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut n = buf.len() as u32;
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut n);
        let _ = windows::Win32::Foundation::CloseHandle(p);
        r.ok()?;
        Some(String::from_utf16_lossy(&buf[..n as usize]))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Botao {
    Esq,
    Dir,
    Duplo,
    /// O botão soltado logo a seguir a um duplo clique: só WM_LBUTTONUP, sem clique simulado.
    SoltarDepoisDeDuplo,
}

/// Mensagem de rato recebida na barra → ação, tendo em conta se a anterior foi um duplo clique.
/// Devolve a ação e o novo valor de "a anterior foi um duplo clique".
pub fn botao_do_rato(msg: u32, depois_de_duplo: bool) -> (Option<Botao>, bool) {
    match msg {
        WM_LBUTTONUP if depois_de_duplo => (Some(Botao::SoltarDepoisDeDuplo), false),
        WM_LBUTTONUP => (Some(Botao::Esq), false),
        WM_LBUTTONDBLCLK => (Some(Botao::Duplo), true),
        WM_RBUTTONUP => (Some(Botao::Dir), false),
        _ => (None, depois_de_duplo),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplo_clique_nao_gera_clique_extra() {
        // Sequência real: DOWN, UP, DBLCLK, UP.
        let (a, f) = botao_do_rato(WM_LBUTTONUP, false);
        assert_eq!((a, f), (Some(Botao::Esq), false));
        let (a, f) = botao_do_rato(WM_LBUTTONDBLCLK, f);
        assert_eq!((a, f), (Some(Botao::Duplo), true));
        let (a, f) = botao_do_rato(WM_LBUTTONUP, f);
        assert_eq!((a, f), (Some(Botao::SoltarDepoisDeDuplo), false));
        assert_eq!(botao_do_rato(WM_LBUTTONUP, f).0, Some(Botao::Esq));
    }

    #[test]
    fn direito_e_outros() {
        assert_eq!(botao_do_rato(WM_RBUTTONUP, true), (Some(Botao::Dir), false));
        assert_eq!(botao_do_rato(WM_MOUSEMOVE, true), (None, true));
    }
}

const NIN_SELECT: u32 = WM_USER;

/// Simula o clique como o Explorer o faria: mensagens de rato para a janela da app, no formato da
/// versão do ícone. `x`, `y` = centro do ícone no ecrã (para o menu aparecer ali).
pub fn clicar(d: &DadosIcone, botao: Botao, x: i32, y: i32) {
    let hwnd = hwnd_de(d.hwnd);
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid != 0 {
            let _ = AllowSetForegroundWindow(pid);
        }
    }
    let seq: &[u32] = match botao {
        Botao::Esq => &[WM_LBUTTONDOWN, WM_LBUTTONUP, NIN_SELECT],
        Botao::Dir => &[WM_RBUTTONDOWN, WM_RBUTTONUP, WM_CONTEXTMENU],
        Botao::Duplo => &[WM_LBUTTONDBLCLK],
        Botao::SoltarDepoisDeDuplo => &[WM_LBUTTONUP],
    };
    for &evento in seq {
        // Versões antigas (< 3) só recebem as mensagens de rato.
        if d.version < 3 && (evento == NIN_SELECT || evento == WM_CONTEXTMENU) {
            continue;
        }
        let (wp, lp) = if d.version >= 4 {
            let xy = ((y as u32 & 0xFFFF) << 16) | (x as u32 & 0xFFFF);
            (WPARAM(xy as usize), LPARAM((((d.uid & 0xFFFF) << 16) | (evento & 0xFFFF)) as isize))
        } else {
            (WPARAM(d.uid as usize), LPARAM(evento as isize))
        };
        unsafe {
            let _ = PostMessageW(Some(hwnd), d.callback_msg, wp, lp);
        }
    }
}

/// Converte um ícone em BGRA pré-multiplicado de `px`×`px`, desenhando-o sobre preto e sobre branco
/// (funciona para ícones com e sem canal alfa).
pub fn icone_bgra(hicon: u32, px: i32) -> Option<Vec<u8>> {
    icone_bgra_h(hicon_de(hicon), px)
}

/// Ícone do executável a `px`×`px` (BGRA pré-multiplicado).
pub fn icone_do_exe(exe: &str, px: i32) -> Option<Vec<u8>> {
    use windows::Win32::UI::Shell::SHDefExtractIconW;
    let caminho: Vec<u16> = exe.encode_utf16().chain(std::iter::once(0)).collect();
    let mut grande = HICON::default();
    unsafe {
        SHDefExtractIconW(windows::core::PCWSTR(caminho.as_ptr()), 0, 0, Some(&mut grande), None, px as u32).ok().ok()?;
        if grande.is_invalid() {
            return None;
        }
        let r = icone_bgra_h(grande, px);
        let _ = DestroyIcon(grande);
        r
    }
}

pub fn icone_bgra_h(icone: HICON, px: i32) -> Option<Vec<u8>> {
    unsafe {
        let ecra = GetDC(None);
        let dc = CreateCompatibleDC(Some(ecra));
        ReleaseDC(None, ecra);
        let bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: px,
                biHeight: -px,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let desenhar = |fundo: u8| -> Option<Vec<u8>> {
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let bmp = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            let antigo = SelectObject(dc, bmp.into());
            let n = (px * px * 4) as usize;
            std::ptr::write_bytes(bits as *mut u8, fundo, n);
            let ok = DrawIconEx(dc, 0, 0, icone, px, px, 0, None, DI_NORMAL).is_ok();
            let _ = GdiFlush();
            let v = std::slice::from_raw_parts(bits as *const u8, n).to_vec();
            SelectObject(dc, antigo);
            let _ = DeleteObject(bmp.into());
            ok.then_some(v)
        };
        let preto = desenhar(0);
        let branco = desenhar(255);
        let _ = DeleteDC(dc);
        let (preto, branco) = (preto?, branco?);
        let mut out = vec![0u8; preto.len()];
        for i in (0..preto.len()).step_by(4) {
            // alfa = 255 − (branco − preto); cor pré-multiplicada = desenho sobre preto.
            let a = 255 - (branco[i + 1] as i32 - preto[i + 1] as i32).clamp(0, 255);
            out[i] = preto[i];
            out[i + 1] = preto[i + 1];
            out[i + 2] = preto[i + 2];
            out[i + 3] = a as u8;
        }
        Some(out)
    }
}

