use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use macshell::geom::scale_px;
use macshell::tray::host::{self, Botao, WM_TRAY_MUDOU};
use macshell::tray::modelo::ListaTray;
use macshell::tray::protocolo::DadosIcone;
use macshell::ui::barra::{Painel, Zona};
use macshell::dock_lugar::LugarDock;
use macshell::janelas;
use macshell::ui::dock::{px_icone_dock, Dock, Margem};
use macshell::jogo;
use macshell::ui::janela::{dispositivo_perdido, reiniciar_grafico};
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};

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
    lista: Arc<Mutex<ListaTray>>,
    /// Ícones à vista (o primeiro fica mais à direita) e os que vão para a seta.
    tray: Vec<DadosIcone>,
    escondidos: Vec<DadosIcone>,
    exes: HashMap<u32, String>,
    imagens: HashMap<(u32, i32), Option<Vec<u8>>>,
    visiveis_cfg: Option<Vec<String>>,
    painel: Option<Painel>,
    apps: Vec<janelas::App>,
    icones_dock: HashMap<(String, i32), Option<Vec<u8>>>,
    dock: Option<Dock>,
    lugar: LugarDock,
    margens: Vec<Margem>,
    em_margem: Option<String>,
    /// Ecrãs ocupados por um jogo/vídeo em ecrã inteiro (a interface sai do caminho neles).
    ocupados: Vec<String>,
    /// Hook de LOCATIONCHANGE só do processo da janela da frente (F11, "borderless").
    hook_frente: Option<(u32, HWINEVENTHOOK)>,
}

const ID_JOGO: usize = 7;

/// A janela da frente mudou de tamanho/posição (só eventos do processo dela).
unsafe extern "system" fn evento_frente(
    _: HWINEVENTHOOK, _evento: u32, h: HWND, id_obj: i32, id_filho: i32, _: u32, _: u32,
) {
    if id_obj == 0 && id_filho == 0 && h == GetForegroundWindow() {
        SetTimer(Some(principal()), ID_JOGO, 50, None);
    }
}

const WM_MOUSELEAVE: u32 = 0x02A3;
const ID_JANELAS: usize = 5;
const ID_MARGEM: usize = 6;

/// Eventos de janelas (fora do processo das apps: nada é injetado). Junta rajadas em 120 ms.
unsafe extern "system" fn evento_janela(
    _: HWINEVENTHOOK, _evento: u32, _h: HWND, id_obj: i32, id_filho: i32, _: u32, _: u32,
) {
    if id_obj == 0 && id_filho == 0 {
        SetTimer(Some(principal()), ID_JANELAS, 120, None);
        SetTimer(Some(principal()), ID_JOGO, 50, None);
    }
}

fn ativar(app: &janelas::App) {
    unsafe {
        let frente = GetForegroundWindow();
        let hs: Vec<HWND> = app.janelas.iter().map(|h| HWND(*h as _)).collect();
        let Some(&h) = hs.first() else { return };
        if hs.contains(&frente) {
            let _ = ShowWindow(frente, SW_MINIMIZE);
        } else {
            if IsIconic(h).as_bool() {
                let _ = ShowWindow(h, SW_RESTORE);
            }
            let _ = SetForegroundWindow(h);
        }
    }
}

/// `%APPDATA%\MacShell\config.json` → `"tray_visiveis": ["Discord.exe", ...]`. Sem ficheiro: tudo à vista.
fn ler_config() -> Option<Vec<String>> {
    let p = std::path::PathBuf::from(std::env::var_os("APPDATA")?).join("MacShell").join("config.json");
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(p).ok()?).ok()?;
    Some(
        v.get("tray_visiveis")?
            .as_array()?
            .iter()
            .filter_map(|x| x.as_str().map(|s| s.to_lowercase()))
            .collect(),
    )
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

thread_local! {
    static DEPOIS_DE_DUPLO: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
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
    fn imagem(&mut self, hicon: u32, px: i32) -> Option<Vec<u8>> {
        self.imagens.entry((hicon, px)).or_insert_with(|| host::icone_bgra(hicon, px)).clone()
    }

    /// Lê a lista partilhada, tira janelas mortas e separa à vista / seta.
    fn recalcular_tray(&mut self) {
        let todos: Vec<DadosIcone> = {
            let Ok(mut l) = self.lista.lock() else { return };
            let mortas: Vec<u32> = l.todos().iter().map(|d| d.hwnd).filter(|h| !host::janela_viva(*h)).collect();
            for h in mortas {
                l.remover_janela_morta(h);
            }
            l.visiveis().into_iter().cloned().collect()
        };
        let (mut a_vista, mut seta) = (Vec::new(), Vec::new());
        for d in todos {
            let exe = self.exes.entry(d.hwnd).or_insert_with(|| host::exe_do_icone(&d).unwrap_or_default()).to_lowercase();
            let nome = exe.rsplit('\\').next().unwrap_or("").to_string();
            match &self.visiveis_cfg {
                Some(cfg) if !cfg.iter().any(|c| *c == exe || *c == nome) => seta.push(d),
                _ => a_vista.push(d),
            }
        }
        self.tray = a_vista;
        self.escondidos = seta;
        let em_uso: Vec<u32> = self.tray.iter().chain(&self.escondidos).map(|d| d.hicon).collect();
        self.imagens.retain(|(h, _), _| em_uso.contains(h));
    }

    /// A GPU foi reiniciada (TDR, driver): recriar barras e Dock com recursos novos.
    fn verificar_dispositivo(&mut self) {
        if !dispositivo_perdido() {
            return;
        }
        medicoes::log("dispositivo grafico perdido: a recriar as janelas");
        self.painel = None;
        self.dock = None;
        self.barras.clear();
        reiniciar_grafico();
        for m in self.monitores.clone() {
            match Barra::new(&m) {
                Ok(b) => self.barras.push(b),
                Err(e) => medicoes::log(&format!("erro a recriar barra {}: {e}", m.id)),
            }
        }
        self.desenhar_tudo();
        self.refazer_dock(false);
        for b in &self.barras {
            b.mostrar(!self.ocupados.contains(&b.monitor.id));
        }
        if let Some(d) = &self.dock {
            d.mostrar(!self.ocupados.contains(&d.monitor.id));
        }
    }

    fn desenhar_tudo(&mut self) {
        let h = hora_atual();
        let tray = self.tray.clone();
        let seta = !self.escondidos.is_empty();
        for i in 0..self.barras.len() {
            let px = self.barras[i].px_icone();
            let imgs: Vec<Option<Vec<u8>>> = tray.iter().map(|d| self.imagem(d.hicon, px)).collect();
            self.barras[i].desenhar("Finder", &h, &imgs, seta);
        }
    }

    fn alternar_painel(&mut self, barra: usize) {
        if self.painel.take().is_some() {
            return;
        }
        let m = self.barras[barra].monitor.clone();
        let (x, _) = self.barras[barra].centro_ecra(Zona::Seta);
        let px = scale_px(macshell::ui::barra::ICONE, m.dpi);
        let lista = self.escondidos.clone();
        let imgs: Vec<Option<Vec<u8>>> = lista.iter().map(|d| self.imagem(d.hicon, px)).collect();
        match Painel::new(&m, x, &imgs) {
            Ok(p) => self.painel = Some(p),
            Err(e) => medicoes::log(&format!("erro no painel: {e}")),
        }
    }

    fn monitor_da_dock(&self) -> Option<Monitor> {
        self.monitores
            .iter()
            .find(|m| m.id == self.lugar.atual)
            .or_else(|| self.monitores.iter().find(|m| m.primary))
            .cloned()
    }

    fn imgs_dock(&mut self, m: &Monitor) -> Vec<Option<Vec<u8>>> {
        let px = px_icone_dock(m);
        let exes: Vec<String> = self.apps.iter().map(|a| a.exe.clone()).collect();
        exes.into_iter()
            .map(|e| self.icones_dock.entry((e.clone(), px)).or_insert_with(|| host::icone_do_exe(&e, px)).clone())
            .collect()
    }

    /// Cria ou atualiza a Dock no ecrã atual. `animar`: a Dock mudou de ecrã.
    fn refazer_dock(&mut self, animar: bool) {
        let Some(m) = self.monitor_da_dock() else { return };
        let imgs = self.imgs_dock(&m);
        match &mut self.dock {
            Some(d) => d.atualizar(&m, &imgs, animar),
            None => match Dock::new(&m, &imgs) {
                Ok(d) => self.dock = Some(d),
                Err(e) => medicoes::log(&format!("erro a criar a Dock: {e}")),
            },
        }
    }

    fn refazer_margens(&mut self) {
        self.margens.clear();
        self.em_margem = None;
        for m in self.monitores.clone() {
            if m.id != self.lugar.atual {
                match Margem::new(&m) {
                    Ok(mg) => self.margens.push(mg),
                    Err(e) => medicoes::log(&format!("erro na margem {}: {e}", m.id)),
                }
            }
        }
    }

    fn atualizar_apps(&mut self) {
        let t = std::time::Instant::now();
        let novas = janelas::fundir_ordem(&self.apps, janelas::listar_apps());
        let d = t.elapsed();
        if d.as_millis() > 5 {
            medicoes::log(&format!("listar apps demorou {} ms", d.as_millis()));
        }
        if novas != self.apps {
            self.apps = novas;
            self.refazer_dock(false);
        }
    }

    /// Recalcula que ecrãs estão ocupados pela janela da frente e esconde/mostra a interface neles.
    fn recalcular_jogo(&mut self) {
        let frente = jogo::frente_atual();
        // Acompanhar mudanças de tamanho só do processo da janela da frente.
        if let Some((h, _)) = &frente {
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(*h, Some(&mut pid)) };
            if self.hook_frente.map(|(p, _)| p) != Some(pid) && pid != std::process::id() {
                unsafe {
                    if let Some((_, antigo)) = self.hook_frente.take() {
                        let _ = UnhookWinEvent(antigo);
                    }
                    let novo = SetWinEventHook(
                        EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(evento_frente),
                        pid, 0, WINEVENT_OUTOFCONTEXT,
                    );
                    self.hook_frente = Some((pid, novo));
                }
            }
        }
        let estado = jogo::estado_notificacoes();
        let ocupados: Vec<String> = match &frente {
            Some((_, f)) => self.monitores.iter().filter(|m| jogo::ecra_ocupado(f, m, estado)).map(|m| m.id.clone()).collect(),
            None => Vec::new(),
        };
        if ocupados == self.ocupados {
            return;
        }
        medicoes::log(&format!(
            "ecras ocupados: {ocupados:?} (frente {:?}, estado {estado})",
            frente.as_ref().map(|(_, f)| f.classe.clone())
        ));
        self.ocupados = ocupados;
        self.painel = None;
        for b in &self.barras {
            b.mostrar(!self.ocupados.contains(&b.monitor.id));
        }
        if let Some(d) = &self.dock {
            d.mostrar(!self.ocupados.contains(&d.monitor.id));
        }
        for mg in &self.margens {
            mg.mostrar(!self.ocupados.contains(&mg.monitor_id));
        }
    }

    fn mover_dock(&mut self, novo: &str) {
        medicoes::log(&format!("Dock -> {novo}"));
        // Sem animação enquanto houver um jogo/vídeo em ecrã inteiro.
        let animar = self.ocupados.is_empty();
        self.refazer_dock(animar);
        self.refazer_margens();
        if let Some(d) = &self.dock {
            d.mostrar(!self.ocupados.contains(&d.monitor.id));
        }
        for mg in &self.margens {
            mg.mostrar(!self.ocupados.contains(&mg.monitor_id));
        }
    }

    /// Clique numa barra, no painel ou na Dock. Devolve true se a janela era nossa.
    fn clique(&mut self, h: HWND, x: i32, botao: Botao) -> bool {
        if let Some(d) = &self.dock {
            if d.hwnd() == h {
                if botao == Botao::Esq {
                    if let Some(app) = d.app_no_ponto(x).and_then(|i| self.apps.get(i)).cloned() {
                        ativar(&app);
                    }
                }
                return true;
            }
        }
        if let Some(p) = &self.painel {
            if p.hwnd() == h {
                if let Some(Zona::Icone(i)) = p.zona_no_ponto(x) {
                    let (cx, cy) = p.centro_ecra(Zona::Icone(i));
                    if let Some(d) = self.escondidos.get(i).cloned() {
                        self.painel = None;
                        host::clicar(&d, botao, cx, cy);
                    }
                }
                return true;
            }
        }
        let Some(b) = self.barras.iter().position(|b| b.hwnd() == h) else { return false };
        medicoes::log(&format!("clique {botao:?} barra {b} x={x} zona={:?}", self.barras[b].zona_no_ponto(x)));
        match self.barras[b].zona_no_ponto(x) {
            Some(Zona::Icone(i)) => {
                self.painel = None;
                let (cx, cy) = self.barras[b].centro_ecra(Zona::Icone(i));
                if let Some(d) = self.tray.get(i).cloned() {
                    if host::janela_viva(d.hwnd) {
                        host::clicar(&d, botao, cx, cy);
                    } else {
                        self.recalcular_tray();
                        self.desenhar_tudo();
                    }
                }
            }
            Some(Zona::Seta) if botao == Botao::Esq => self.alternar_painel(b),
            _ => self.painel = None,
        }
        true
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
        let primario = novos.iter().find(|m| m.primary).map(|m| m.id.clone()).unwrap_or_default();
        for id in &d.removed {
            self.lugar.monitor_removido(id, &primario);
        }
        self.monitores = novos;
        self.desenhar_tudo();
        self.refazer_dock(false);
        self.refazer_margens();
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

fn tratar(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
    let botao = if matches!(msg, WM_LBUTTONUP | WM_RBUTTONUP | WM_LBUTTONDBLCLK) {
        let (b, duplo) = host::botao_do_rato(msg, DEPOIS_DE_DUPLO.with(|d| d.get()));
        DEPOIS_DE_DUPLO.with(|d| d.set(duplo));
        b
    } else {
        None
    };
    if let Some(botao) = botao {
        let x = (l.0 & 0xFFFF) as i16 as i32;
        let mut nossa = false;
        com_app(|a| nossa = a.clique(h, x, botao));
        return nossa.then_some(LRESULT(0));
    }
    if msg == WM_TRAY_MUDOU {
        com_app(|a| {
            a.recalcular_tray();
            a.desenhar_tudo();
            a.verificar_dispositivo();
        });
        return Some(LRESULT(0));
    }
    // O Explorer reiniciou: a barra de tarefas foi recriada (e as AppBars precisam de se registar).
    if msg != 0 && msg == unsafe { MSG_TASKBAR_CREATED } && h == principal() {
        medicoes::log("TaskbarCreated");
        unsafe { SetTimer(Some(principal()), ID_REESCONDER, 500, None) };
        return Some(LRESULT(0));
    }
    match msg {
        WM_TIMER if w.0 == ID_JOGO => {
            unsafe { let _ = KillTimer(Some(h), ID_JOGO); }
            com_app(|a| a.recalcular_jogo());
            Some(LRESULT(0))
        }
        WM_TIMER if w.0 == ID_JANELAS => {
            unsafe { let _ = KillTimer(Some(h), ID_JANELAS); }
            com_app(|a| {
                a.atualizar_apps();
                a.verificar_dispositivo();
            });
            Some(LRESULT(0))
        }
        // Rato numa margem inferior sem Dock: começa a contar; volta a ver passados 280 ms.
        WM_MOUSEMOVE => {
            let mut nossa = false;
            com_app(|a| {
                let Some(id) = a.margens.iter().find(|m| m.hwnd == h).map(|m| m.monitor_id.clone()) else { return };
                nossa = true;
                if a.em_margem.as_deref() != Some(id.as_str()) {
                    a.em_margem = Some(id.clone());
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: h,
                        dwHoverTime: 0,
                    };
                    unsafe {
                        let _ = TrackMouseEvent(&mut tme);
                        SetTimer(Some(principal()), ID_MARGEM, 280, None);
                    }
                    a.lugar.rato_na_margem(&id, std::time::Instant::now());
                }
            });
            nossa.then_some(LRESULT(0))
        }
        WM_MOUSELEAVE => {
            com_app(|a| {
                if a.margens.iter().any(|m| m.hwnd == h) {
                    a.em_margem = None;
                    a.lugar.rato_saiu();
                }
            });
            None
        }
        WM_TIMER if w.0 == ID_MARGEM => {
            unsafe { let _ = KillTimer(Some(h), ID_MARGEM); }
            com_app(|a| {
                if let Some(id) = a.em_margem.clone() {
                    if let Some(novo) = a.lugar.rato_na_margem(&id, std::time::Instant::now()) {
                        a.mover_dock(&novo);
                    }
                }
            });
            Some(LRESULT(0))
        }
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
            com_app(|a| {
                a.desenhar_tudo();
                a.verificar_dispositivo();
            });
            Some(LRESULT(0))
        }
        WM_TIMER if w.0 == ID_ECRAS => {
            unsafe { let _ = KillTimer(Some(h), ID_ECRAS); }
            com_app(|a| {
                a.atualizar_ecras();
                a.verificar_dispositivo();
            });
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

    // Diagnóstico: só a área de notificação, lista os ícones recebidos e sai.
    if args.iter().any(|a| a == "--tray-teste") {
        let h = criar_hwnd(WS_EX_TOOLWINDOW, WS_POPUP, Rect::default(), w!("MacShell tray teste")).unwrap();
        let lista = macshell::tray::host::iniciar(h);
        std::thread::sleep(std::time::Duration::from_secs(4));
        for d in lista.lock().unwrap().todos() {
            println!(
                "{:<45} v{} cb=0x{:X} hicon=0x{:X} est={} tip={:?}",
                macshell::tray::host::exe_do_icone(d).unwrap_or_default().rsplit('\\').next().unwrap_or("").to_string(),
                d.version, d.callback_msg, d.hicon, d.estado, d.tip
            );
        }
        return;
    }

    // Uma só instância: duas disputavam o estado e reencaminhavam a área de notificação entre si.
    let _instancia = unsafe {
        let m = CreateMutexW(None, false, w!("Local\\MacShell"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            medicoes::log("ja existe uma instancia a correr: a sair");
            return;
        }
        m
    };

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

    // O vigilante arranca ANTES de esconder: sem ele, nunca se esconde a barra de tarefas.
    let vigilante = std::env::current_exe().and_then(|p| {
        std::process::Command::new(p.with_file_name("macshell-guard.exe"))
            .args(["--pid", &std::process::id().to_string(), "--hwnd", &(principal.0 as isize).to_string()])
            .spawn()
    });
    if let Err(e) = vigilante {
        medicoes::log(&format!("vigilante nao arrancou ({e}): a sair sem esconder a barra de tarefas"));
        return;
    }

    let monitores = enumerate_monitors();
    let estado = taskbar::esconder(&monitores).expect("gravar estado");
    let mut barras = Vec::new();
    for m in &monitores {
        match Barra::new(m) {
            Ok(b) => barras.push(b),
            Err(e) => medicoes::log(&format!("erro a criar barra {}: {e}", m.id)),
        }
    }
    let lista = host::iniciar(principal);
    let primario = monitores.iter().find(|m| m.primary).map(|m| m.id.clone()).unwrap_or_default();
    APP.with(|a| {
        *a.borrow_mut() = Some(App {
            monitores,
            barras,
            lista,
            tray: Vec::new(),
            escondidos: Vec::new(),
            exes: HashMap::new(),
            imagens: HashMap::new(),
            visiveis_cfg: ler_config(),
            painel: None,
            apps: Vec::new(),
            icones_dock: HashMap::new(),
            dock: None,
            lugar: LugarDock::new(&primario),
            margens: Vec::new(),
            em_margem: None,
            ocupados: Vec::new(),
            hook_frente: None,
        })
    });
    taskbar::reaplicar_se_preciso();
    com_app(|a| {
        a.desenhar_tudo();
        a.atualizar_apps();
        a.refazer_dock(false);
        a.refazer_margens();
        a.recalcular_jogo();
    });
    unsafe {
        let f = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
        SetWinEventHook(EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE, None, Some(evento_janela), 0, 0, f);
        SetWinEventHook(EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_NAMECHANGE, None, Some(evento_janela), 0, 0, f);
        SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(evento_janela), 0, 0, f);
    }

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
