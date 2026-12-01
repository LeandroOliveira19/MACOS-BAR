//! Vigilante: se o MacShell morrer ou deixar de responder, repõe a barra de tarefas do Windows.
#![windows_subsystem = "windows"]

use std::time::Duration;

use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, WAIT_TIMEOUT, WPARAM};
use windows::Win32::System::Threading::{
    OpenProcess, TerminateProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
};
use windows::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, SMTO_ABORTIFHUNG, WM_NULL};

use macshell::estado::{caminho_estado, carregar};
use macshell::guarda::{decidir, estado_e_do_vigiado, Acao};
use macshell::medicoes::log;
use macshell::taskbar::{reiniciar_explorer, repor};

fn arg(nome: &str) -> Option<isize> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == nome).and_then(|i| a.get(i + 1)).and_then(|v| v.parse().ok())
}

fn main() {
    let (Some(pid), Some(hwnd)) = (arg("--pid"), arg("--hwnd")) else { return };
    let hwnd = HWND(hwnd as _);
    let processo = unsafe { OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, pid as u32) };
    let Ok(processo) = processo else { return };
    log(&format!("vigilante a observar pid {pid}"));

    let mut falhas = 0;
    loop {
        std::thread::sleep(Duration::from_secs(2));
        let vivo = unsafe { WaitForSingleObject(processo, 0) } == WAIT_TIMEOUT;
        let respondeu = vivo
            && unsafe {
                SendMessageTimeoutW(hwnd, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 2000, None)
            }
            .0 != 0;
        let (acao, n) = decidir(vivo, respondeu, falhas);
        falhas = n;
        if acao == Acao::Repor {
            // Sem estado gravado = o MacShell saiu normalmente e já repôs tudo.
            // Estado de outro pid = já arrancou uma execução nova; não é nosso.
            if let Some(e) = carregar(&caminho_estado()).ok().filter(|e| estado_e_do_vigiado(e.pid_principal, pid as u32)) {
                if vivo {
                    log("MacShell bloqueado: a terminar o processo");
                    unsafe {
                        let _ = TerminateProcess(processo, 1);
                    }
                }
                log(&format!("vigilante a repor (vivo={vivo})"));
                if repor(&e).is_err() {
                    reiniciar_explorer();
                }
            }
            break;
        }
    }
    unsafe {
        let _ = CloseHandle(processo);
    }
}
