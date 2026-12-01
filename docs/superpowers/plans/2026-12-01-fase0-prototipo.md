# Fase 0 — Protótipo dos riscos — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Provar no PC alvo os 5 riscos da Fase 0 (ícones em segundo plano, dois ecrãs, jogos, consumo, esconder/repor a barra de tarefas) com um protótipo Rust mínimo e medido.

**Architecture:** Um crate Rust com dois binários: `macshell` (barras de menus por ecrã, Dock, host da área de notificação, deteção de jogo) e `macshell-guard` (vigilante que repõe a barra de tarefas). A lógica de decisão vive em módulos puros testados com `cargo test`; o código Win32 é fino e verificado por passos manuais com saídas medidas. O thread da interface nunca faz trabalho lento.

**Tech Stack:** Rust estável (toolchain MSVC), crate `windows` (versão estável mais recente, ≥ 0.61), `serde` + `serde_json` (estado/config), Direct2D/DirectWrite + DirectComposition + DWM backdrop, PresentMon (medição de FPS, ferramenta externa).

**Spec:** `docs/specs/2026-12-01-interface-mac-design.md`

## Global Constraints

- Nada é injetado em nenhum processo: proibido `SetWindowsHookEx` com DLL, `CreateRemoteThread`, `WriteProcessMemory`, `ReadProcessMemory`.
- Proibidos hooks globais `WH_KEYBOARD_LL` / `WH_MOUSE_LL`. Atalhos só com `RegisterHotKey`. `SetWinEventHook` só com `WINEVENT_OUTOFCONTEXT`.
- Sem polling: tudo por mensagens/eventos; temporizadores só enquanto uma animação ou uma espera concreta estiver ativa.
- O thread da interface nunca bloqueia; nenhum bloqueio > 50 ms.
- Metas: RAM total < 120 MB; CPU ~0% em repouso; GPU 0 em repouso e com jogo à frente; animações ao ritmo do ecrã (240 Hz no principal).
- Per-Monitor DPI Aware v2 (manifesto). Escalas 125%/150% por ecrã.
- A barra de tarefas do Windows é **escondida** (não ocultação automática) e reposta ao sair, ao crashar e com o atalho de emergência.
- Sem acessos à internet. Sem serviços nem drivers. Direitos normais do utilizador.
- Textos da interface em português de Portugal.
- Não se copia código, shaders nem ficheiros do WacOS. Código de terceiros só com licença permissiva e aviso mantido.
- Pastas: estado e logs em `%LOCALAPPDATA%\MacShell\` (`estado.json`, `medicoes.log`); configuração em `%APPDATA%\MacShell\config.json`.
- Atalho de emergência: **Ctrl+Alt+Shift+Q** (sai e repõe tudo).

## Review Focus

1. **Explorer reinicia enquanto o protótipo corre** → a barra de tarefas volta a ficar escondida e os ícones em segundo plano reaparecem (mensagem `TaskbarCreated`). Teste: Task 4 e Task 5.
2. **Processo principal morto à força** (`taskkill /f`) → a barra de tarefas e a área de trabalho voltam em ≤ 6 s. Teste: Task 4.
3. **Apps com ícone já abertas antes de arrancar** (Steam, Discord) → aparecem sem as reiniciar. Teste: Task 5.
4. **Monitor externo ligado/desligado ou escala mudada com o protótipo a correr** → barras recriadas no sítio certo, nítidas, sem duplicados; a Dock passa para um ecrã existente. Teste: Task 2 e Task 6.
5. **Apps de 32 bits e apps com `NOTIFYICON_VERSION_4`** → clique esquerdo/direito abre o menu certo. Teste: Task 5.

---

## Estrutura de ficheiros

```
Cargo.toml
build.rs                     # incorpora o manifesto (DPI PerMonitorV2)
macshell.manifest
src/lib.rs                   # declara os módulos
src/geom.rs                  # Rect e operações (puro)
src/monitors.rs              # enumeração de ecrãs + DPI (Win32)
src/estado.rs                # estado persistido para repor o sistema (puro + fs)
src/taskbar.rs               # esconder/repor barra de tarefas e área de trabalho (Win32)
src/guarda.rs                # decisão do vigilante (puro)
src/medicoes.rs              # RAM, deteção de bloqueios do UI thread, frame stats
src/ui/janela.rs             # janela base: DComp + D2D + backdrop DWM
src/ui/barra.rs              # barra de menus por ecrã (AppBar no topo)
src/ui/dock.rs               # Dock e janelas de margem
src/tray/protocolo.rs        # descodificar WM_COPYDATA da área de notificação (puro)
src/tray/modelo.rs           # lista de ícones (puro)
src/tray/host.rs             # janela Shell_TrayWnd própria + reencaminhamento (Win32)
src/janelas.rs               # filtro de janelas "de barra de tarefas" (puro) + enumeração
src/dock_lugar.rs            # em que ecrã está a Dock (puro)
src/jogo.rs                  # decisão de ecrã inteiro/jogo (puro) + WinEvent hook
src/bin/macshell.rs
src/bin/macshell-guard.rs
tools/medir.ps1              # mede RAM/CPU dos dois processos durante N segundos
docs/fase0-resultados.md     # relatório final
```

---

### Task 1: Ambiente e esqueleto

**Files:**
- Create: `Cargo.toml`, `build.rs`, `macshell.manifest`, `src/lib.rs`, `src/bin/macshell.rs`, `src/bin/macshell-guard.rs`, `.gitignore`

**Interfaces:**
- Produces: crate `macshell` (lib) com binários `macshell` e `macshell-guard`.

- [ ] **Step 1: Pedir confirmação ao utilizador e instalar Rust (rustup, toolchain `stable-x86_64-pc-windows-msvc`) e Visual Studio Build Tools 2022 (workload "Desktop development with C++", Windows 11 SDK).** Via `winget install Rustlang.Rustup` e `winget install Microsoft.VisualStudio.2022.BuildTools` com o workload indicado.
- [ ] **Step 2: Verificar** — Run: `cargo --version; rustc --version` → Expected: versões impressas, sem erro.
- [ ] **Step 3: `git init`, criar o crate** com `[lib]` + dois `[[bin]]`, `windows` com as features necessárias às tasks seguintes (`Win32_Foundation`, `Win32_UI_WindowsAndMessaging`, `Win32_UI_Shell`, `Win32_Graphics_Gdi`, `Win32_Graphics_Dwm`, `Win32_Graphics_Direct2D`, `Win32_Graphics_Direct2D_Common`, `Win32_Graphics_DirectWrite`, `Win32_Graphics_DirectComposition`, `Win32_Graphics_Direct3D11`, `Win32_Graphics_Direct3D`, `Win32_Graphics_Dxgi`, `Win32_Graphics_Dxgi_Common`, `Win32_System_Threading`, `Win32_System_ProcessStatus`, `Win32_System_DataExchange`, `Win32_UI_HiDpi`, `Win32_UI_Input_KeyboardAndMouse`, `Win32_UI_Accessibility`, `Win32_System_Com`). `build.rs` incorpora `macshell.manifest` com `<dpiAwareness>PerMonitorV2</dpiAwareness>`. Os `main` imprimem só "MacShell protótipo".
- [ ] **Step 4: Verificar** — Run: `cargo build --release; cargo test` → Expected: compila; `test result: ok. 0 passed`.
- [ ] **Step 5: Commit** — `git add -A; git commit -m "chore: esqueleto do protótipo"`

---

### Task 2: Geometria e ecrãs

**Files:**
- Create: `src/geom.rs`, `src/monitors.rs`

**Interfaces:**
- Produces:
  - `#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub struct Rect { pub left: i32, pub top: i32, pub right: i32, pub bottom: i32 }` com `width()`, `height()`, `contains_rect(&self, o: &Rect) -> bool`, `contains_point(&self, x: i32, y: i32) -> bool`.
  - `pub fn scale_px(logical: f32, dpi: u32) -> i32` (arredonda; 96 dpi = 100%).
  - `#[derive(Clone, Debug, PartialEq)] pub struct Monitor { pub id: String /* nome do dispositivo */, pub rect: Rect, pub work: Rect, pub dpi: u32, pub primary: bool }`
  - `pub fn enumerate_monitors() -> Vec<Monitor>` (EnumDisplayMonitors + GetMonitorInfoW + GetDpiForMonitor MDT_EFFECTIVE_DPI).
  - `pub fn diff_monitors(old: &[Monitor], new: &[Monitor]) -> MonitorDiff` com `pub struct MonitorDiff { pub added: Vec<String>, pub removed: Vec<String>, pub changed: Vec<String> }` (changed = mesmo id, rect ou dpi diferente).

- [ ] **Step 1: Testes que falham** em `src/geom.rs` e `src/monitors.rs`:

```rust
#[test] fn scale_125_e_150() { assert_eq!(scale_px(24.0, 120), 30); assert_eq!(scale_px(24.0, 144), 36); }
#[test] fn contem_janela_maior_que_monitor() {
    let m = Rect{left:0,top:0,right:2560,bottom:1440};
    assert!(Rect{left:-8,top:-8,right:2568,bottom:1448}.contains_rect(&m));
    assert!(!Rect{left:0,top:0,right:2560,bottom:1400}.contains_rect(&m));
}
#[test] fn diff_detecta_desligar_e_mudar_escala() {
    let a = vec![mon("\\\\.\\DISPLAY1",144), mon("\\\\.\\DISPLAY2",120)];
    let b = vec![mon("\\\\.\\DISPLAY1",120)];
    let d = diff_monitors(&a,&b);
    assert_eq!(d.removed, vec!["\\\\.\\DISPLAY2"]); assert_eq!(d.changed, vec!["\\\\.\\DISPLAY1"]); assert!(d.added.is_empty());
}
```
(`mon(id, dpi)` é um helper de teste com rect fixo.)

- [ ] **Step 2: Run** `cargo test geom monitors` → Expected: FAIL (funções não definidas).
- [ ] **Step 3: Implementar** as interfaces acima.
- [ ] **Step 4: Run** `cargo test` → Expected: PASS. Adicionar ao `macshell` um modo `--listar-ecras` que imprime os monitores; Run `cargo run --bin macshell -- --listar-ecras` → Expected: 2 linhas, uma com `primary: true`, dpi 120 ou 144 conforme a escala.
- [ ] **Step 5: Commit** — `git commit -am "feat: geometria e enumeração de ecrãs"`

---

### Task 3: Janela base com vidro, barra de menus por ecrã e medições

**Files:**
- Create: `src/ui/janela.rs`, `src/ui/barra.rs`, `src/medicoes.rs`
- Modify: `src/bin/macshell.rs`

**Interfaces:**
- Consumes: `Monitor`, `enumerate_monitors`, `diff_monitors`, `scale_px` (Task 2).
- Produces:
  - `pub struct Janela` com `pub fn new(rect: Rect, dpi: u32) -> windows::core::Result<Janela>`, `pub fn hwnd(&self) -> HWND`, `pub fn set_rect(&mut self, rect: Rect, dpi: u32)`, `pub fn draw(&mut self, f: impl FnOnce(&ID2D1DeviceContext))`.
    Decisão: janela `WS_POPUP` com `WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP`; um único `ID3D11Device`/`ID2D1Device` partilhado por todas as janelas; swap chain de composição `DXGI_ALPHA_MODE_PREMULTIPLIED` ligada a um visual DirectComposition; backdrop com `DwmSetWindowAttribute(DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_TRANSIENTWINDOW)` + `DWMWA_USE_IMMERSIVE_DARK_MODE` conforme o tema. Desenha só quando algo muda (sem ciclo contínuo).
  - `pub struct Barra` (uma por ecrã): `pub fn new(m: &Monitor) -> Result<Barra>`; altura lógica **24 px**; regista-se como AppBar no topo (`SHAppBarMessage` `ABM_NEW` + `ABM_QUERYPOS`/`ABM_SETPOS`, `ABE_TOP`); desenha à esquerda "" + nome da app ativa (placeholder "Finder") e à direita o relógio `HH:MM` (temporizador alinhado ao minuto, não por segundo). Destrói-se com `ABM_REMOVE`.
  - `medicoes.rs`: `pub fn working_set_mb() -> f64`; `pub struct DetetorBloqueios` — thread que faz `SendMessageTimeoutW(hwnd_ui, WM_NULL, …, 50ms)` a cada 500 ms e escreve em `medicoes.log` cada resposta > 50 ms com a duração; `pub fn log(linha: &str)` (acrescenta com hora).
  - Ao receber `WM_DISPLAYCHANGE` / `WM_DPICHANGED` / `WM_SETTINGCHANGE(SPI_SETWORKAREA)`: reenumera e aplica `diff_monitors` (cria/destrói/move barras).

- [ ] **Step 1: Teste puro que falha** em `src/ui/barra.rs`:

```rust
#[test] fn rect_da_barra_por_escala() {
    let m = Monitor{ id:"A".into(), rect:Rect{left:2560,top:0,right:4480,bottom:1080}, work:Rect{left:2560,top:0,right:4480,bottom:1032}, dpi:144, primary:false };
    assert_eq!(rect_barra(&m), Rect{left:2560,top:0,right:4480,bottom:36});
}
```
`pub fn rect_barra(m: &Monitor) -> Rect`.
- [ ] **Step 2: Run** `cargo test rect_da_barra` → FAIL.
- [ ] **Step 3: Implementar** `rect_barra`, `Janela`, `Barra`, `medicoes`.
- [ ] **Step 4: Run** `cargo test` → PASS.
- [ ] **Step 5: Verificação manual (registar resultados em `docs/fase0-resultados.md`)** — `cargo run --release --bin macshell`:
  - Barra com vidro visível no topo de **ambos** os ecrãs, texto nítido em cada escala; janelas maximizadas ficam por baixo da barra.
  - Mudar a escala de um ecrã nas Definições → a barra desse ecrã ajusta-se sem reiniciar; desligar o monitor externo → a barra dele desaparece; voltar a ligar → reaparece (Review Focus 4).
  - `medicoes.log` sem linhas de bloqueio durante 5 min de uso normal. Se o backdrop não aparecer com `WS_EX_NOREDIRECTIONBITMAP`, registar isso e testar `DwmExtendFrameIntoClientArea(-1)` antes de qualquer alternativa.
- [ ] **Step 6: Commit** — `git commit -am "feat: barra de menus por ecrã com vidro e medições"`

---

### Task 4: Esconder/repor a barra de tarefas, emergência e vigilante

**Files:**
- Create: `src/estado.rs`, `src/taskbar.rs`, `src/guarda.rs`
- Modify: `src/bin/macshell.rs`, `src/bin/macshell-guard.rs`

**Interfaces:**
- Consumes: `Monitor`, `enumerate_monitors` (Task 2); `medicoes::log` (Task 3).
- Produces:
  - `#[derive(Serialize, Deserialize, Debug, PartialEq, Default)] pub struct Estado { pub barra_escondida: bool, pub areas_originais: Vec<(String, Rect)>, pub pid_principal: u32 }`; `pub fn guardar(e: &Estado, caminho: &Path) -> io::Result<()>` (escreve num temporário e renomeia); `pub fn carregar(caminho: &Path) -> io::Result<Estado>`; `pub fn caminho_estado() -> PathBuf` (`%LOCALAPPDATA%\MacShell\estado.json`). `Rect` passa a derivar `Serialize, Deserialize`.
  - `taskbar.rs`: `pub fn esconder(monitores: &[Monitor]) -> Result<Estado>` (grava o estado **antes** de mexer; `ShowWindow(SW_HIDE)` em `Shell_TrayWnd` e em todos os `Shell_SecondaryTrayWnd`; define a área de trabalho de cada ecrã com `SPI_SETWORKAREA` = `rect` menos a barra de menus, sem reserva em baixo); `pub fn repor(e: &Estado) -> Result<()>` (mostra as barras, repõe `areas_originais`, apaga `estado.json`); `pub fn reaplicar_se_preciso(monitores: &[Monitor])` chamado em `TaskbarCreated` e `WM_SETTINGCHANGE(SPI_SETWORKAREA)` — só reescreve se a área atual diferir da desejada (evita ciclos).
  - `guarda.rs`: `#[derive(Debug, PartialEq)] pub enum Acao { Nada, Repor }`; `pub fn decidir(processo_vivo: bool, respondeu: bool, falhas_seguidas: u32) -> (Acao, u32)` — regra: processo morto → `Repor`; não respondeu → incrementa; **3 falhas seguidas** (verificação a cada 2 s, timeout 2 s) → `Repor`; respondeu → zera.
  - `macshell` arranca `macshell-guard --pid <pid>`; ao arrancar, se existir `estado.json` de uma execução anterior, chama `repor` primeiro. `RegisterHotKey(MOD_CONTROL|MOD_ALT|MOD_SHIFT, 'Q')` → `repor` + sair. O vigilante faz `SendMessageTimeoutW(WM_NULL, 2000ms)` à janela principal; ao decidir `Repor`, carrega `estado.json`, chama `repor` e termina. Se `repor` falhar, reinicia o Explorer (`taskkill /f /im explorer.exe` + `explorer.exe`).

- [ ] **Step 1: Testes que falham:**

```rust
// guarda.rs
#[test] fn morto_repor_logo() { assert_eq!(decidir(false, false, 0).0, Acao::Repor); }
#[test] fn tres_falhas_seguidas() {
    let (a,n) = decidir(true,false,0); assert_eq!((a,n),(Acao::Nada,1));
    let (a,n) = decidir(true,false,n); assert_eq!((a,n),(Acao::Nada,2));
    assert_eq!(decidir(true,false,n).0, Acao::Repor);
}
#[test] fn resposta_zera() { assert_eq!(decidir(true,true,2), (Acao::Nada,0)); }
// estado.rs
#[test] fn ida_e_volta() {
    let p = std::env::temp_dir().join("macshell-teste-estado.json");
    let e = Estado{ barra_escondida:true, areas_originais: vec![("A".into(), Rect{left:0,top:0,right:10,bottom:9})], pid_principal: 42 };
    guardar(&e,&p).unwrap(); assert_eq!(carregar(&p).unwrap(), e);
}
```
- [ ] **Step 2: Run** `cargo test guarda estado` → FAIL.
- [ ] **Step 3: Implementar** as interfaces acima.
- [ ] **Step 4: Run** `cargo test` → PASS.
- [ ] **Step 5: Verificação manual (registar em `docs/fase0-resultados.md`):**
  - Arrancar: barra de tarefas desaparece nos dois ecrãs; janela maximizada ocupa até ao fundo.
  - `Ctrl+Alt+Shift+Q` → barra de tarefas e áreas de trabalho voltam ao normal.
  - Review Focus 2: arrancar e `taskkill /f /im macshell.exe` → barra de tarefas de volta em ≤ 6 s (cronometrar).
  - Review Focus 1: com o protótipo a correr, `taskkill /f /im explorer.exe; start explorer.exe` → a barra de tarefas volta a ficar escondida em ≤ 2 s.
  - `medicoes.log`: em 60 s parado, nenhuma reaplicação de área de trabalho (contar linhas "area reaplicada" = 0). **Se a área de trabalho não estabilizar sem ocultação automática, parar e reportar ao utilizador** (o design proíbe a ocultação automática).
- [ ] **Step 6: Commit** — `git commit -am "feat: esconder e repor a barra de tarefas com vigilante"`

---

### Task 5: Ícones em segundo plano (área de notificação)

**Files:**
- Create: `src/tray/protocolo.rs`, `src/tray/modelo.rs`, `src/tray/host.rs`
- Modify: `src/ui/barra.rs`, `src/bin/macshell.rs`

**Interfaces:**
- Consumes: `Barra` (Task 3), `taskbar::reaplicar_se_preciso` (Task 4).
- Produces:
  - `protocolo.rs` (puro): `pub enum MsgTray { Icone { cmd: Cmd, dados: DadosIcone }, AppBar(Vec<u8>), PosicaoIcone { hwnd: u32, uid: u32 }, Outro(usize) }`; `pub enum Cmd { Add, Modify, Delete, SetFocus, SetVersion }`; `pub struct DadosIcone { pub hwnd: u32, pub uid: u32, pub flags: u32, pub callback_msg: u32, pub hicon: u32, pub tip: String, pub version: u32, pub guid: Option<[u8;16]> }`; `pub fn descodificar(dw_data: usize, bytes: &[u8]) -> Result<MsgTray, ErroTray>`.
    Formato (dwData = 1): `u32 assinatura (0x34753423)`, `u32 NIM_*`, depois `NOTIFYICONDATAW` com **campos de handle em 32 bits** (`cbSize u32, hWnd u32, uID u32, uFlags u32, uCallbackMessage u32, hIcon u32, szTip [u16;128], dwState u32, dwStateMask u32, szInfo [u16;256], uVersion/uTimeout u32, szInfoTitle [u16;64], dwInfoFlags u32, guidItem [u8;16], hBalloonIcon u32`). dwData = 0 → mensagem de AppBar (reencaminhar intacta). dwData = 3 → pedido de posição do ícone. **Confirmar o layout no Step 5 com apps reais antes de avançar.**
  - `modelo.rs` (puro): `pub struct ListaTray`, `pub fn aplicar(&mut self, cmd: Cmd, d: DadosIcone) -> bool` (devolve se mudou; chave = `guid` se existir, senão `(hwnd, uid)`; `Modify` só atualiza os campos indicados por `flags` (NIF_ICON=0x2, NIF_TIP=0x4, NIF_MESSAGE=0x1); `NIS_HIDDEN` em `dwState` esconde); `pub fn visiveis(&self) -> Vec<&DadosIcone>`; `pub fn remover_janela_morta(&mut self, hwnd: u32)`.
  - `host.rs`: cria uma janela de classe `Shell_TrayWnd` própria, `WS_EX_TOPMOST | WS_EX_TOOLWINDOW`, invisível, **colocada acima da do Explorer na ordem Z** para que `FindWindow("Shell_TrayWnd")` a encontre primeiro; em `WM_COPYDATA`: dwData 1 → atualiza `ListaTray` e reencaminha a cópia para a `Shell_TrayWnd` do Explorer com `SendMessageTimeoutW(…, SMTO_ABORTIFHUNG, 200ms)`; dwData 0 e 3 → reencaminhar e devolver a resposta do Explorer (para 3, devolver a posição do nosso ícone na barra). Após criar, difunde `RegisterWindowMessageW("TaskbarCreated")` com `SendNotifyMessageW(HWND_BROADCAST, …)` para as apps já abertas registarem os ícones. Reencaminhamento corre num thread próprio para nunca bloquear a interface.
  - `pub fn clicar(d: &DadosIcone, botao: Botao, x: i32, y: i32)` com `pub enum Botao { Esq, Dir, Duplo }`: `AllowSetForegroundWindow(pid da janela)`; versão < 4: `PostMessageW(hwnd, callback_msg, uid, WM_LBUTTONUP | WM_RBUTTONUP | WM_LBUTTONDBLCLK)`; versão 4: `wParam = MAKEWPARAM(x, y)`, `lParam = MAKELPARAM(msg, uid)` e envia também `NIN_SELECT` / `WM_CONTEXTMENU` como o Explorer faz.
  - Barra: desenha os ícones visíveis à direita (16 px lógicos, espaçamento 6 px), por ordem de chegada; os não fixados em `config.json` (`"tray_visiveis": [ "<caminho do exe>", … ]`) ficam numa seta "›" que abre um painel com o resto. Ícone desenhado a partir de `CopyIcon(hicon)` convertido para bitmap D2D quando muda (não a cada frame).

- [ ] **Step 1: Testes que falham:**

```rust
// protocolo.rs — bytes montados por um helper de teste `montar(nim, hwnd, uid, flags, cb, hicon, tip, version)`
#[test] fn assinatura_errada() { let mut b = montar(0,1,1,0,0,0,"",0); b[0]=0; assert!(descodificar(1,&b).is_err()); }
#[test] fn add_com_tooltip() {
    let b = montar(0 /*NIM_ADD*/, 0x1234, 7, 0x7, 0x8001, 0x55, "Steam", 0);
    match descodificar(1,&b).unwrap() { MsgTray::Icone{cmd:Cmd::Add, dados} => { assert_eq!((dados.hwnd,dados.uid,dados.callback_msg,dados.hicon),(0x1234,7,0x8001,0x55)); assert_eq!(dados.tip,"Steam"); } _ => panic!() }
}
#[test] fn appbar_passa_intacta() { assert!(matches!(descodificar(0,&[1,2,3]).unwrap(), MsgTray::AppBar(v) if v==vec![1,2,3])); }
// modelo.rs
#[test] fn modify_so_muda_campos_das_flags() {
    let mut l = ListaTray::default();
    l.aplicar(Cmd::Add, d(1,1,0x7,0x55,"A"));
    l.aplicar(Cmd::Modify, d(1,1,0x4 /*só NIF_TIP*/,0x99,"B"));
    let v = l.visiveis(); assert_eq!((v[0].hicon, v[0].tip.as_str()), (0x55,"B"));
}
#[test] fn delete_e_janela_morta() {
    let mut l = ListaTray::default();
    l.aplicar(Cmd::Add, d(1,1,7,1,"A")); l.aplicar(Cmd::Add, d(2,1,7,1,"B"));
    l.aplicar(Cmd::Delete, d(1,1,0,0,"")); l.remover_janela_morta(2);
    assert!(l.visiveis().is_empty());
}
```
- [ ] **Step 2: Run** `cargo test tray` → FAIL.
- [ ] **Step 3: Implementar** `protocolo`, `modelo`, `host`, `clicar` e o desenho na barra.
- [ ] **Step 4: Run** `cargo test` → PASS.
- [ ] **Step 5: Verificação manual — critério de paragem da Fase 0 (registar em `docs/fase0-resultados.md`):**
  - Review Focus 3: com Steam, Discord, NVIDIA App e um app de 32 bits já abertos, arrancar → os ícones aparecem em ≤ 3 s sem reiniciar as apps.
  - Review Focus 5: clique esquerdo e direito em cada um abre a janela/menu certo e o menu fica à frente; duplo clique funciona no Steam.
  - Fechar o Discord → o ícone desaparece; abrir de novo → reaparece.
  - Review Focus 1: reiniciar o Explorer → os ícones continuam/reaparecem e o Explorer continua a funcionar (Win+E, menu Iniciar).
  - Notificações do Windows continuam a aparecer.
  - **Se ícones existentes não aparecerem ou os cliques não abrirem os menus de forma fiável: parar e rever o design com o utilizador.**
- [ ] **Step 6: Commit** — `git commit -am "feat: ícones em segundo plano na barra de menus"`

---

### Task 6: Dock mínima que muda de ecrã

**Files:**
- Create: `src/janelas.rs`, `src/dock_lugar.rs`, `src/ui/dock.rs`
- Modify: `src/bin/macshell.rs`

**Interfaces:**
- Consumes: `Janela`, `Monitor`, `diff_monitors`, `medicoes`.
- Produces:
  - `janelas.rs`: `pub struct InfoJanela { pub visivel: bool, pub dono: bool, pub tool: bool, pub app_window: bool, pub cloaked: bool, pub titulo_vazio: bool }`; `pub fn e_de_barra(i: &InfoJanela) -> bool` — regra: visível, não cloaked (`DWMWA_CLOAKED`), e (`app_window` ou (sem dono e não `tool`)), título não vazio. `pub fn listar_apps() -> Vec<App>` com `pub struct App { pub exe: PathBuf, pub janelas: Vec<HWND> }` (agrupado por executável; corre fora do UI thread). Atualizações por `SetWinEventHook(EVENT_OBJECT_SHOW / EVENT_OBJECT_DESTROY / EVENT_SYSTEM_FOREGROUND, WINEVENT_OUTOFCONTEXT)`.
  - `dock_lugar.rs`: `pub struct LugarDock { pub atual: String, entrada: Option<(String, Instant)> }`; `pub fn new(primario: &str) -> Self`; `pub fn rato_na_margem(&mut self, monitor: &str, agora: Instant) -> Option<String>` — devolve o novo ecrã quando o rato fica na margem inferior de **outro** ecrã ≥ **250 ms**; `pub fn rato_saiu(&mut self)`; `pub fn monitor_removido(&mut self, id: &str, primario: &str)` (se era o atual, passa ao primário).
  - `ui/dock.rs`: Dock em baixo e centrada no ecrã `atual`, altura lógica 64 px, ícones 48 px (de `SHGetFileInfoW`/`IShellItemImageFactory`, extraídos num thread), ponto por baixo das apps abertas; clique: sem janela → nada nesta fase; com janela → `SetForegroundWindow` (se já em primeiro plano → minimizar). Fixadas e Reciclagem ficam para a Fase 1. Uma janela de margem de 2 px lógicos, transparente e `WS_EX_NOACTIVATE`, no fundo de cada ecrã que não tem a Dock, que alimenta `rato_na_margem`. Animação de mudança: deslizar 180 ms com `DCompositionWaitForCompositorClock`, só durante a animação.

- [ ] **Step 1: Testes que falham:**

```rust
// janelas.rs
#[test] fn filtra_tool_e_cloaked() {
    let base = InfoJanela{visivel:true,dono:false,tool:false,app_window:false,cloaked:false,titulo_vazio:false};
    assert!(e_de_barra(&base));
    assert!(!e_de_barra(&InfoJanela{tool:true, ..base}));
    assert!(!e_de_barra(&InfoJanela{cloaked:true, ..base}));
    assert!(e_de_barra(&InfoJanela{dono:true, app_window:true, ..base}));
}
// dock_lugar.rs
#[test] fn muda_so_depois_de_250ms() {
    let t0 = Instant::now(); let mut l = LugarDock::new("A");
    assert_eq!(l.rato_na_margem("B", t0), None);
    assert_eq!(l.rato_na_margem("B", t0 + Duration::from_millis(200)), None);
    assert_eq!(l.rato_na_margem("B", t0 + Duration::from_millis(260)), Some("B".into()));
    assert_eq!(l.atual, "B");
}
#[test] fn sair_reinicia_contagem() {
    let t0 = Instant::now(); let mut l = LugarDock::new("A");
    l.rato_na_margem("B", t0); l.rato_saiu();
    assert_eq!(l.rato_na_margem("B", t0 + Duration::from_millis(300)), None);
}
#[test] fn monitor_removido_volta_ao_primario() { let mut l = LugarDock::new("A"); l.atual = "B".into(); l.monitor_removido("B","A"); assert_eq!(l.atual,"A"); }
```
- [ ] **Step 2: Run** `cargo test janelas dock_lugar` → FAIL.
- [ ] **Step 3: Implementar.**
- [ ] **Step 4: Run** `cargo test` → PASS.
- [ ] **Step 5: Verificação manual (registar):** Dock no ecrã principal com as apps abertas; encostar o rato ao fundo do outro ecrã ~¼ s → a Dock desliza para lá; abrir/fechar apps atualiza a Dock em ≤ 0,5 s; Review Focus 4: desligar o monitor com a Dock nele → volta ao principal; `medicoes.log` sem bloqueios.
- [ ] **Step 6: Commit** — `git commit -am "feat: Dock mínima que muda de ecrã"`

---

### Task 7: Jogos e ecrã inteiro

**Files:**
- Create: `src/jogo.rs`
- Modify: `src/ui/barra.rs`, `src/ui/dock.rs`, `src/bin/macshell.rs`

**Interfaces:**
- Consumes: `Rect`, `Monitor`, `Barra`, Dock, `LugarDock`.
- Produces:
  - `pub struct Frente { pub rect: Rect, pub classe: String, pub e_nossa: bool }`; `pub fn ecra_ocupado(f: &Frente, m: &Monitor, estado_notif: u32) -> bool` — `true` se `estado_notif` for `QUNS_RUNNING_D3D_FULL_SCREEN` (3) ou `QUNS_PRESENTATION_MODE` (4) e a janela estiver nesse monitor, **ou** se `f.rect.contains_rect(&m.rect)`; sempre `false` para `e_nossa` e para classes `Progman`, `WorkerW`, `Shell_TrayWnd`.
  - Hook `SetWinEventHook(EVENT_SYSTEM_FOREGROUND, …)` e `EVENT_OBJECT_LOCATIONCHANGE` filtrado à janela em primeiro plano, ambos `WINEVENT_OUTOFCONTEXT`; recalcula por ecrã. Ecrã ocupado: barra e Dock desse ecrã `ShowWindow(SW_HIDE)`, perdem `TOPMOST`, janela de margem desse ecrã também escondida; nunca chamam `SetForegroundWindow`. Enquanto **algum** ecrã estiver ocupado: sem animações nem efeitos contínuos em lado nenhum.

- [ ] **Step 1: Testes que falham:**

```rust
#[test] fn borderless_ocupa() { assert!(ecra_ocupado(&fr(0,0,2560,1440,"UnrealWindow"), &m(0,0,2560,1440), 2)); }
#[test] fn janela_maximizada_normal_nao_ocupa() { assert!(!ecra_ocupado(&fr(0,36,2560,1440,"Chrome_WidgetWin_1"), &m(0,0,2560,1440), 2)); }
#[test] fn d3d_exclusivo_ocupa() { assert!(ecra_ocupado(&fr(0,0,1920,1080,"SDL_app"), &m(0,0,2560,1440), 3)); }
#[test] fn ambiente_de_trabalho_nunca() { assert!(!ecra_ocupado(&fr(0,0,2560,1440,"WorkerW"), &m(0,0,2560,1440), 2)); }
#[test] fn so_o_ecra_do_jogo() { assert!(!ecra_ocupado(&fr(0,0,2560,1440,"Valve001"), &m(2560,0,4480,1080), 2)); }
```
(`fr`, `m` são helpers de teste.)
- [ ] **Step 2: Run** `cargo test jogo` → FAIL.
- [ ] **Step 3: Implementar.**
- [ ] **Step 4: Run** `cargo test` → PASS.
- [ ] **Step 5: Verificação manual (registar):** CS2 em ecrã inteiro e em "borderless"; EA FC 27; Minecraft em janela e em ecrã inteiro (F11): barra e Dock somem só no ecrã do jogo e continuam no outro; Alt+Tab e Win+Tab saem e voltam ao jogo à primeira (5 tentativas cada); nenhum aviso de anti-cheat. Abrir um vídeo em ecrã inteiro no browser → também esconde.
- [ ] **Step 6: Commit** — `git commit -am "feat: esconder a interface no ecrã do jogo"`

---

### Task 8: Medições finais e decisão

**Files:**
- Create: `tools/medir.ps1`, `docs/fase0-resultados.md`

**Interfaces:**
- Consumes: todos os binários; `medicoes.log`.

- [ ] **Step 1: Escrever `tools/medir.ps1 -Segundos <n>`** que amostra a cada segundo `WorkingSet64` e tempo de CPU de `macshell` e `macshell-guard` (Get-Process) e imprime média/máximo de RAM (MB) e CPU (%, normalizado a 16 threads lógicos).
- [ ] **Step 2: Medir em repouso** — Run: `.\tools\medir.ps1 -Segundos 300` com o protótipo parado no ambiente de trabalho → Expected: RAM máx. < 120 MB; CPU média ≤ 0,2%.
- [ ] **Step 3: Medir GPU** — Gestor de Tarefas › Detalhes, coluna GPU, 2 min em repouso → Expected: 0% para `macshell`.
- [ ] **Step 4: Fluidez** — durante a mudança de ecrã da Dock (20 vezes), `medicoes.log` regista intervalos entre frames; Expected: ≥ 95% dos frames a ≤ 4,6 ms (240 Hz) no ecrã principal e nenhum bloqueio > 50 ms.
- [ ] **Step 5: FPS em jogos** — PresentMon, 3 min no mesmo cenário de CS2 e de EA FC 27, sem e com o protótipo → Expected: diferença de FPS médio e de 1% low dentro de ±2% (ruído).
- [ ] **Step 6: Escrever `docs/fase0-resultados.md`**: tabela com cada verificação das Tasks 3–7 (OK/Falhou + números), as medições acima, problemas encontrados e a recomendação: avançar para a Fase 1 sobre este código, refazer partes, ou rever o design. Apresentar ao utilizador.
- [ ] **Step 7: Commit** — `git add -A; git commit -m "docs: resultados da Fase 0"`
