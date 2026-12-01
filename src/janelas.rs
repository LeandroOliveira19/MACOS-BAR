//! Que janelas contam como "apps abertas" (as que a barra de tarefas mostraria).

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InfoJanela {
    pub visivel: bool,
    pub dono: bool,
    pub tool: bool,
    pub app_window: bool,
    pub cloaked: bool,
    pub titulo_vazio: bool,
}

/// Visível, não "cloaked", com título, e (WS_EX_APPWINDOW, ou sem dono e não ferramenta).
pub fn e_de_barra(i: &InfoJanela) -> bool {
    i.visivel && !i.cloaked && !i.titulo_vazio && (i.app_window || (!i.dono && !i.tool))
}

use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Caminho do executável dono de uma janela ("" se não for possível saber).
pub fn exe_da_janela(h: HWND) -> String {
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

pub fn info_janela(h: HWND) -> InfoJanela {
    unsafe {
        let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
        InfoJanela {
            visivel: IsWindowVisible(h).as_bool(),
            dono: GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid()),
            tool: ex & WS_EX_TOOLWINDOW.0 != 0,
            app_window: ex & WS_EX_APPWINDOW.0 != 0,
            cloaked: cloaked != 0,
            titulo_vazio: GetWindowTextLengthW(h) == 0,
        }
    }
}

/// Uma app aberta: executável e as suas janelas (por ordem Z, a de cima primeiro).
#[derive(Debug, Clone, PartialEq)]
pub struct App {
    pub exe: String,
    pub janelas: Vec<isize>,
}

/// Apps com janelas "de barra de tarefas", agrupadas por executável, excluindo este processo.
pub fn listar_apps() -> Vec<App> {
    unsafe extern "system" fn cb(h: HWND, lp: LPARAM) -> BOOL {
        let v = &mut *(lp.0 as *mut Vec<HWND>);
        if e_de_barra(&info_janela(h)) {
            v.push(h);
        }
        true.into()
    }
    let mut hs: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut hs as *mut _ as isize));
    }
    let meu = std::process::id();
    let mut apps: Vec<App> = Vec::new();
    for h in hs {
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
        if pid == meu {
            continue;
        }
        let exe = exe_da_janela(h);
        match apps.iter_mut().find(|a| a.exe.eq_ignore_ascii_case(&exe)) {
            Some(a) => a.janelas.push(h.0 as isize),
            None => apps.push(App { exe, janelas: vec![h.0 as isize] }),
        }
    }
    apps
}

/// Mantém a ordem anterior (as apps não saltam de lugar); as novas vão para o fim.
pub fn fundir_ordem(antes: &[App], agora: Vec<App>) -> Vec<App> {
    let mut r: Vec<App> = antes
        .iter()
        .filter_map(|a| agora.iter().find(|b| b.exe.eq_ignore_ascii_case(&a.exe)).cloned())
        .collect();
    for b in agora {
        if !r.iter().any(|a| a.exe.eq_ignore_ascii_case(&b.exe)) {
            r.push(b);
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordem_estavel_e_novas_no_fim() {
        let a = |e: &str| App { exe: e.into(), janelas: vec![1] };
        let antes = vec![a("x.exe"), a("y.exe"), a("z.exe")];
        let agora = vec![a("z.exe"), a("novo.exe"), a("X.EXE")];
        let r: Vec<String> = fundir_ordem(&antes, agora).into_iter().map(|a| a.exe).collect();
        assert_eq!(r, vec!["X.EXE", "z.exe", "novo.exe"]);
    }
}

#[cfg(test)]
mod tests_filtro {
    use super::*;

    #[test]
    fn filtra_tool_e_cloaked() {
        let base = InfoJanela { visivel: true, dono: false, tool: false, app_window: false, cloaked: false, titulo_vazio: false };
        assert!(e_de_barra(&base));
        assert!(!e_de_barra(&InfoJanela { tool: true, ..base }));
        assert!(!e_de_barra(&InfoJanela { cloaked: true, ..base }));
        assert!(e_de_barra(&InfoJanela { dono: true, app_window: true, ..base }));
    }

    #[test]
    fn invisivel_ou_sem_titulo_nao_conta() {
        let base = InfoJanela { visivel: true, dono: false, tool: false, app_window: false, cloaked: false, titulo_vazio: false };
        assert!(!e_de_barra(&InfoJanela { visivel: false, ..base }));
        assert!(!e_de_barra(&InfoJanela { titulo_vazio: true, ..base }));
        assert!(!e_de_barra(&InfoJanela { dono: true, ..base }));
    }
}
