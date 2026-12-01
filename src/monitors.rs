//! Ecrãs ligados, com escala por ecrã.

use crate::geom::Rect;

#[derive(Clone, Debug, PartialEq)]
pub struct Monitor {
    /// Nome do dispositivo (ex.: `\\.\DISPLAY1`).
    pub id: String,
    pub rect: Rect,
    pub work: Rect,
    pub dpi: u32,
    pub primary: bool,
}

#[derive(Debug, Default, PartialEq)]
pub struct MonitorDiff {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub changed: Vec<String>,
}

/// Compara duas listas de ecrãs pelo `id`. `changed` = mesmo id com `rect` ou `dpi` diferente
/// (mudanças só na área de trabalho não contam: são feitas pela própria interface).
pub fn diff_monitors(old: &[Monitor], new: &[Monitor]) -> MonitorDiff {
    let mut d = MonitorDiff::default();
    for n in new {
        match old.iter().find(|o| o.id == n.id) {
            None => d.added.push(n.id.clone()),
            Some(o) if o.rect != n.rect || o.dpi != n.dpi => d.changed.push(n.id.clone()),
            Some(_) => {}
        }
    }
    for o in old {
        if !new.iter().any(|n| n.id == o.id) {
            d.removed.push(o.id.clone());
        }
    }
    d
}

fn rect_de(r: &windows::Win32::Foundation::RECT) -> Rect {
    Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
}

/// Lista os ecrãs ligados (EnumDisplayMonitors + GetMonitorInfoW + GetDpiForMonitor).
pub fn enumerate_monitors() -> Vec<Monitor> {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
    };
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;

    unsafe extern "system" fn cb(h: HMONITOR, _: HDC, _: *mut RECT, lp: LPARAM) -> BOOL {
        let lista = &mut *(lp.0 as *mut Vec<Monitor>);
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(h, &mut info as *mut _ as *mut MONITORINFO).as_bool() {
            let (mut dx, mut dy) = (96u32, 96u32);
            let _ = GetDpiForMonitor(h, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            let fim = info.szDevice.iter().position(|&c| c == 0).unwrap_or(info.szDevice.len());
            lista.push(Monitor {
                id: String::from_utf16_lossy(&info.szDevice[..fim]),
                rect: rect_de(&info.monitorInfo.rcMonitor),
                work: rect_de(&info.monitorInfo.rcWork),
                dpi: dx,
                primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
            });
        }
        true.into()
    }

    let mut lista: Vec<Monitor> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut lista as *mut _ as isize));
    }
    lista
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mon(id: &str, dpi: u32) -> Monitor {
        let r = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };
        Monitor { id: id.into(), rect: r, work: r, dpi, primary: false }
    }

    #[test]
    fn diff_detecta_desligar_e_mudar_escala() {
        let a = vec![mon("\\\\.\\DISPLAY1", 144), mon("\\\\.\\DISPLAY2", 120)];
        let b = vec![mon("\\\\.\\DISPLAY1", 120)];
        let d = diff_monitors(&a, &b);
        assert_eq!(d.removed, vec!["\\\\.\\DISPLAY2"]);
        assert_eq!(d.changed, vec!["\\\\.\\DISPLAY1"]);
        assert!(d.added.is_empty());
    }

    #[test]
    fn diff_detecta_ligar() {
        let a = vec![mon("A", 120)];
        let b = vec![mon("A", 120), mon("B", 144)];
        assert_eq!(diff_monitors(&a, &b), MonitorDiff { added: vec!["B".into()], ..Default::default() });
    }

    #[test]
    fn mudar_so_a_area_de_trabalho_nao_conta() {
        let a = vec![mon("A", 120)];
        let mut b = a.clone();
        b[0].work.bottom = 1032;
        assert_eq!(diff_monitors(&a, &b), MonitorDiff::default());
    }
}
