use std::cell::RefCell;

use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Console::SetConsoleCtrlHandler;
use windows::Win32::UI::Shell::ABN_POSCHANGED;
use windows::Win32::UI::WindowsAndMessaging::*;

use macshell::geom::Rect;
use macshell::medicoes::{self, DetetorBloqueios};
use macshell::monitors::{diff_monitors, enumerate_monitors, Monitor};
use macshell::ui::barra::{Barra, WM_APPBAR};
use macshell::ui::janela::{criar_hwnd, definir_tratador};

use macshell::estado::{caminho_estado, carregar};
use macshell::taskbar;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT,
};

const ID_RELOGIO: usize = 1;
const ID_ECRAS: usize = 2;
const ID_MEMORIA: usize = 3;
const ID_REESCONDER: usize = 4;
const ID_EMERGENCIA: i32 = 1;

struct App {
    monitores: Vec<Monitor>,
    barras: Vec<Barra>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

static mut PRINCIPAL: isize = 0;
static mut MSG_TASKBAR_CREATED: u32 = 0;

fn hora_atual() -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{:02}:{:02}", t.wHour, t.wMinute)
}

fn ms_ate_proximo_minuto() -> u32 {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    (60_000 - (t.wSecond as u32 * 1000 + t.wMilliseconds as u32)).max(50)
}

impl App {
    fn desenhar_tudo(&mut self) {
        let h = hora_atual();
        for b in &mut self.barras {
            b.desenhar("Finder", &h);
        }
    }

    fn atualizar_ecras(&mut self) {
        let novos = enumerate_monitors();
        let d = diff_monitors(&self.monitores, &novos);
        if d.added.is_empty() && d.removed.is_empty() && d.changed.is_empty() {
            return;
        }
        medicoes::log(&format!("ecras: +{:?} -{:?} ~{:?}", d.added, d.removed, d.changed));
        self.barras.retain(|b| !d.removed.contains(&b.monitor.id));
        for id in &d.changed {
            if let (Some(b), Some(m)) = (
                self.barras.iter_mut().find(|b| &b.monitor.id == id),
                novos.iter().find(|m| &m.id == id),
            ) {
                b.atualizar_monitor(m);
            }
        }
        for id in &d.added {
            if let Some(m) = novos.iter().find(|m| &m.id == id) {
                match Barra::new(m) {
                    Ok(b) => self.barras.push(b),
                    Err(e) => medicoes::log(&format!("erro a criar barra {id}: {e}")),
                }
            }
        }
        self.monitores = novos;
        self.desenhar_tudo();
    }
}

fn com_app(f: impl FnOnce(&mut App)) {
    APP.with(|a| {
        if let Ok(mut g) = a.try_borrow_mut() {
            if let Some(app) = g.as_mut() {
                f(app);
            }
        }
    });
}

fn tratar(h: HWND, msg: u32, w: WPARAM, _l: LPARAM) -> Option<LRESULT> {
    // O Explorer reiniciou: a barra de tarefas foi recriada (e as AppBars precisam de se registar).
    if msg != 0 && msg == unsafe { MSG_TASKBAR_CREATED } && h == principal() {
        medicoes::log("TaskbarCreated");
        unsafe { SetTimer(Some(principal()), ID_REESCONDER, 500, None) };
        return Some(LRESULT(0));
    }
    match msg {
        WM_TIMER if w.0 == ID_REESCONDER => {
            unsafe { let _ = KillTimer(Some(h), ID_REESCONDER); }
            com_app(|a| {
                for b in &mut a.barras {
                    b.reregistar();
                }
            });
            taskbar::reaplicar_se_preciso();
            Some(LRESULT(0))
        }
        WM_HOTKEY if w.0 as i32 == ID_EMERGENCIA => {
            medicoes::log("atalho de emergencia");
            unsafe { PostQuitMessage(0) };
            Some(LRESULT(0))
        }
        WM_TIMER if w.0 == ID_RELOGIO => {
            unsafe { SetTimer(Some(h), ID_RELOGIO, ms_ate_proximo_minuto(), None) };
            com_app(|a| a.desenhar_tudo());
            Some(LRESULT(0))
        }
        WM_TIMER if w.0 == ID_ECRAS => {
            unsafe { let _ = KillTimer(Some(h), ID_ECRAS); }
            com_app(|a| a.atualizar_ecras());
            taskbar::reaplicar_se_preciso();
            Some(LRESULT(0))
        }
        WM_TIMER if w.0 == ID_MEMORIA => {
            medicoes::log(&format!("RAM {:.1} MB", medicoes::working_set_mb()));
            Some(LRESULT(0))
        }
        // Mudanças de ecrãs/escala: junta as mensagens seguidas num só recálculo (300 ms).
        WM_DISPLAYCHANGE | WM_DPICHANGED => {
            unsafe { SetTimer(Some(principal()), ID_ECRAS, 300, None) };
            Some(LRESULT(0))
        }
        WM_SETTINGCHANGE if w.0 as u32 == SPI_SETWORKAREA.0 => {
            unsafe { SetTimer(Some(principal()), ID_ECRAS, 300, None) };
            None
        }
        WM_APPBAR if w.0 as u32 == ABN_POSCHANGED => {
            com_app(|a| {
                if let Some(b) = a.barras.iter_mut().find(|b| b.hwnd() == h) {
                    b.posicionar();
                }
            });
            Some(LRESULT(0))
        }
        WM_CLOSE if h == principal() => {
            unsafe { PostQuitMessage(0) };
            Some(LRESULT(0))
        }
        _ => None,
    }
}

fn principal() -> HWND {
    HWND(unsafe { PRINCIPAL } as _)
}

unsafe extern "system" fn ctrl_c(_: u32) -> windows::core::BOOL {
    let _ = PostMessageW(Some(principal()), WM_CLOSE, WPARAM(0), LPARAM(0));
    true.into()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--listar-ecras") {
        for m in enumerate_monitors() {
            println!("{m:?}");
        }
        return;
    }

    definir_tratador(tratar);
    let principal = criar_hwnd(
        WS_EX_TOOLWINDOW,
        WS_POPUP,
        Rect { left: 0, top: 0, right: 1, bottom: 1 },
        w!("MacShell principal"),
    )
    .expect("janela principal");
    unsafe {
        PRINCIPAL = principal.0 as isize;
        let _ = SetConsoleCtrlHandler(Some(ctrl_c), true);
    }
    medicoes::log("arranque");

    // Uma execução anterior não repôs o sistema (crash): repor antes de começar.
    if let Ok(antigo) = carregar(&caminho_estado()) {
        medicoes::log("estado antigo encontrado: a repor primeiro");
        let _ = taskbar::repor(&antigo);
    }

    unsafe {
        MSG_TASKBAR_CREATED = RegisterWindowMessageW(w!("TaskbarCreated"));
        let _ = RegisterHotKey(
            Some(principal),
            ID_EMERGENCIA,
            MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT,
            'Q' as u32,
        );
    }

    let monitores = enumerate_monitors();
    let estado = taskbar::esconder(&monitores).expect("gravar estado");
    let _vigilante = std::env::current_exe().ok().and_then(|p| {
        std::process::Command::new(p.with_file_name("macshell-guard.exe"))
            .args(["--pid", &std::process::id().to_string(), "--hwnd", &(principal.0 as isize).to_string()])
            .spawn()
            .ok()
    });
    let mut barras = Vec::new();
    for m in &monitores {
        match Barra::new(m) {
            Ok(b) => barras.push(b),
            Err(e) => medicoes::log(&format!("erro a criar barra {}: {e}", m.id)),
        }
    }
    APP.with(|a| *a.borrow_mut() = Some(App { monitores, barras }));
    taskbar::reaplicar_se_preciso();
    com_app(|a| a.desenhar_tudo());

    let _detetor = DetetorBloqueios::iniciar(principal);
    unsafe {
        SetTimer(Some(principal), ID_RELOGIO, ms_ate_proximo_minuto(), None);
        SetTimer(Some(principal), ID_MEMORIA, 60_000, None);
    }
    medicoes::log(&format!("pronto, RAM {:.1} MB", medicoes::working_set_mb()));

    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    // Sai: as barras libertam o espaço reservado (ABM_REMOVE) ao serem destruídas.
    APP.with(|a| *a.borrow_mut() = None);
    if taskbar::repor(&estado).is_err() {
        taskbar::reiniciar_explorer();
    }
    medicoes::log("saida");
}
