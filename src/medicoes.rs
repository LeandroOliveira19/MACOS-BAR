//! Medições do protótipo: RAM, bloqueios do thread da interface e registo em ficheiro.

use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::Threading::GetCurrentProcess;
use windows::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, SMTO_NORMAL, WM_NULL};

/// Limite a partir do qual uma resposta lenta do thread da interface conta como bloqueio.
pub const LIMITE_BLOQUEIO: Duration = Duration::from_millis(50);

pub fn pasta_local() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let p = base.join("MacShell");
    let _ = std::fs::create_dir_all(&p);
    p
}

pub fn hora() -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{:02}:{:02}:{:02}.{:03}", t.wHour, t.wMinute, t.wSecond, t.wMilliseconds)
}

/// Acrescenta uma linha com hora a `medicoes.log`.
pub fn log(linha: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(pasta_local().join("medicoes.log"))
    {
        let _ = writeln!(f, "{} {}", hora(), linha);
    }
}

pub fn working_set_mb() -> f64 {
    let mut c = PROCESS_MEMORY_COUNTERS::default();
    unsafe {
        let _ = GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut c,
            std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        );
    }
    c.WorkingSetSize as f64 / (1024.0 * 1024.0)
}

/// Thread que pergunta ao thread da interface "estás aí?" a cada 500 ms e regista respostas > 50 ms.
pub struct DetetorBloqueios;

impl DetetorBloqueios {
    pub fn iniciar(hwnd_ui: HWND) -> DetetorBloqueios {
        let h = hwnd_ui.0 as isize;
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(500));
            let t = Instant::now();
            unsafe {
                SendMessageTimeoutW(HWND(h as _), WM_NULL, WPARAM(0), LPARAM(0), SMTO_NORMAL, 5000, None);
            }
            let d = t.elapsed();
            if d > LIMITE_BLOQUEIO {
                log(&format!("BLOQUEIO interface {} ms", d.as_millis()));
            }
        });
        DetetorBloqueios
    }
}
