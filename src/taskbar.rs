//! Esconder e repor a barra de tarefas do Windows.
//! Não usa a ocultação automática (causava áreas de trabalho a mudar constantemente no WacOS).
//!
//! Não se reescreve a área de trabalho: o Explorer recalcula-a a partir das AppBars (incluindo a
//! barra de tarefas escondida) e repõe a reserva em baixo de cada vez, o que dava uma disputa
//! contínua (~1,6 vezes por segundo, medido). A reserva em baixo fica e é o espaço da Dock, como
//! no macOS com a Dock sempre visível. A barra de menus reserva o topo como AppBar.

use std::io;

use windows::core::w;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::estado::{caminho_estado, guardar, Estado};
use crate::geom::Rect;
use crate::medicoes::log;
use crate::monitors::Monitor;

/// O caminho do executável é o do Explorer? (A nossa área de notificação usa a mesma classe
/// `Shell_TrayWnd`; nunca podemos confundi-la com a barra de tarefas.)
pub fn e_do_explorer(caminho: &str) -> bool {
    caminho.rsplit('\\').next().is_some_and(|n| n.eq_ignore_ascii_case("explorer.exe"))
}

fn exe_da_janela(h: HWND) -> String {
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let mut buf = [0u16; 1024];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut n).is_ok();
        let _ = windows::Win32::Foundation::CloseHandle(p);
        if ok { String::from_utf16_lossy(&buf[..n as usize]) } else { String::new() }
    }
}

/// Janelas da barra de tarefas do Explorer (principal + uma por ecrã secundário), só do explorer.exe.
fn barras_do_windows() -> Vec<HWND> {
    let mut v = Vec::new();
    for classe in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")] {
        let mut depois: Option<HWND> = None;
        unsafe {
            while let Ok(h) = FindWindowExW(None, depois, classe, None) {
                if h.is_invalid() {
                    break;
                }
                if e_do_explorer(&exe_da_janela(h)) {
                    v.push(h);
                }
                depois = Some(h);
            }
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_o_explorer_conta() {
        assert!(e_do_explorer("C:\\Windows\\explorer.exe"));
        assert!(e_do_explorer("C:\\WINDOWS\\Explorer.EXE"));
        assert!(!e_do_explorer("C:\\x\\macshell.exe"));
        assert!(!e_do_explorer("C:\\x\\notexplorer.exe"));
        assert!(!e_do_explorer(""));
    }
}

fn definir_area(r: Rect) -> bool {
    let rc = RECT { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
    unsafe {
        SystemParametersInfoW(SPI_SETWORKAREA, 0, Some(&rc as *const _ as _), SPIF_SENDCHANGE).is_ok()
    }
}

fn esconder_barras_do_windows() {
    for h in barras_do_windows() {
        unsafe {
            let _ = ShowWindow(h, SW_HIDE);
        }
    }
}

/// Grava o estado ANTES de mexer e esconde a barra de tarefas.
pub fn esconder(monitores: &[Monitor]) -> io::Result<Estado> {
    let e = Estado {
        barra_escondida: true,
        areas_originais: monitores.iter().map(|m| (m.id.clone(), m.work)).collect(),
        pid_principal: std::process::id(),
    };
    guardar(&e, &caminho_estado())?;
    esconder_barras_do_windows();
    log("barra de tarefas escondida");
    Ok(e)
}

/// Volta a esconder a barra de tarefas (o Explorer reiniciou ou voltou a mostrá-la).
pub fn reaplicar_se_preciso() {
    esconder_barras_do_windows();
}

/// Mostra de novo a barra de tarefas, repõe as áreas originais e apaga o estado.
pub fn repor(e: &Estado) -> io::Result<()> {
    let barras = barras_do_windows();
    for h in &barras {
        unsafe {
            let _ = ShowWindow(*h, SW_SHOWNA);
        }
    }
    for (_, r) in &e.areas_originais {
        definir_area(*r);
    }
    let _ = std::fs::remove_file(caminho_estado());
    log("barra de tarefas reposta");
    if barras.is_empty() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "barra de tarefas não encontrada"));
    }
    Ok(())
}

/// Último recurso: reiniciar o Explorer (recria a barra de tarefas e recalcula as áreas).
pub fn reiniciar_explorer() {
    log("a reiniciar o Explorer");
    let _ = std::process::Command::new("taskkill").args(["/f", "/im", "explorer.exe"]).status();
    let _ = std::process::Command::new("explorer.exe").spawn();
}

