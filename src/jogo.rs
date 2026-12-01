//! Jogos e ecrã inteiro: em que ecrã a interface deve sair do caminho.

use crate::geom::Rect;
use crate::monitors::Monitor;

/// `SHQueryUserNotificationState`: D3D em ecrã inteiro exclusivo.
pub const QUNS_RUNNING_D3D_FULL_SCREEN: u32 = 3;
/// `SHQueryUserNotificationState`: modo de apresentação.
pub const QUNS_PRESENTATION_MODE: u32 = 4;

/// Classes do próprio ambiente de trabalho / barra de tarefas: nunca contam como "ecrã inteiro".
const CLASSES_DO_SISTEMA: [&str; 4] = ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"];

#[derive(Debug, Clone, PartialEq)]
pub struct Frente {
    pub rect: Rect,
    pub classe: String,
    pub e_nossa: bool,
}

/// O ecrã `m` está ocupado pela janela da frente (jogo, vídeo em ecrã inteiro, "borderless")?
pub fn ecra_ocupado(f: &Frente, m: &Monitor, estado_notif: u32) -> bool {
    if f.e_nossa || CLASSES_DO_SISTEMA.contains(&f.classe.as_str()) {
        return false;
    }
    if estado_notif == QUNS_RUNNING_D3D_FULL_SCREEN || estado_notif == QUNS_PRESENTATION_MODE {
        // Ecrã inteiro exclusivo: a janela pode ter outra resolução; conta o ecrã onde está o centro.
        let (cx, cy) = ((f.rect.left + f.rect.right) / 2, (f.rect.top + f.rect.bottom) / 2);
        if m.rect.contains_point(cx, cy) {
            return true;
        }
    }
    f.rect.contains_rect(&m.rect)
}

/// A janela da frente neste momento (None se não houver).
pub fn frente_atual() -> Option<(windows::Win32::Foundation::HWND, Frente)> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId};
    unsafe {
        let h = GetForegroundWindow();
        if h.is_invalid() {
            return None;
        }
        let mut r = RECT::default();
        GetWindowRect(h, &mut r).ok()?;
        let mut buf = [0u16; 256];
        let n = GetClassNameW(h, &mut buf) as usize;
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        Some((
            h,
            Frente {
                rect: Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom },
                classe: String::from_utf16_lossy(&buf[..n]),
                e_nossa: pid == std::process::id(),
            },
        ))
    }
}

/// Estado de notificações do utilizador (ecrã inteiro D3D, apresentação, ...).
pub fn estado_notificacoes() -> u32 {
    unsafe { windows::Win32::UI::Shell::SHQueryUserNotificationState().map(|e| e.0 as u32).unwrap_or(0) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fr(l: i32, t: i32, r: i32, b: i32, classe: &str) -> Frente {
        Frente { rect: Rect { left: l, top: t, right: r, bottom: b }, classe: classe.into(), e_nossa: false }
    }

    fn m(l: i32, t: i32, r: i32, b: i32) -> Monitor {
        let rect = Rect { left: l, top: t, right: r, bottom: b };
        Monitor { id: "M".into(), rect, work: rect, dpi: 96, primary: true }
    }

    #[test]
    fn borderless_ocupa() {
        assert!(ecra_ocupado(&fr(0, 0, 2560, 1440, "UnrealWindow"), &m(0, 0, 2560, 1440), 2));
    }

    #[test]
    fn janela_maximizada_normal_nao_ocupa() {
        assert!(!ecra_ocupado(&fr(0, 36, 2560, 1440, "Chrome_WidgetWin_1"), &m(0, 0, 2560, 1440), 2));
    }

    #[test]
    fn d3d_exclusivo_ocupa() {
        assert!(ecra_ocupado(&fr(0, 0, 1920, 1080, "SDL_app"), &m(0, 0, 2560, 1440), 3));
    }

    #[test]
    fn ambiente_de_trabalho_nunca() {
        assert!(!ecra_ocupado(&fr(0, 0, 2560, 1440, "WorkerW"), &m(0, 0, 2560, 1440), 2));
    }

    #[test]
    fn so_o_ecra_do_jogo() {
        assert!(!ecra_ocupado(&fr(0, 0, 2560, 1440, "Valve001"), &m(2560, 0, 4480, 1440), 2));
        assert!(!ecra_ocupado(&fr(0, 0, 2560, 1440, "Valve001"), &m(2560, 0, 4480, 1440), 3));
    }

    #[test]
    fn as_nossas_janelas_nunca() {
        let mut f = fr(0, 0, 2560, 1440, "MacShellJanela");
        f.e_nossa = true;
        assert!(!ecra_ocupado(&f, &m(0, 0, 2560, 1440), 3));
    }

    #[test]
    fn ecra_acima_com_coordenadas_negativas() {
        assert!(ecra_ocupado(&fr(314, -1080, 2234, 0, "Chrome_WidgetWin_1"), &m(314, -1080, 2234, 0), 2));
        assert!(!ecra_ocupado(&fr(314, -1080, 2234, 0, "Chrome_WidgetWin_1"), &m(0, 0, 2560, 1440), 2));
    }
}
