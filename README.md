# MACOS-BAR (MacShell)

Interface ao estilo do macOS para Windows 11: barra de menus, Dock e ícones em segundo plano,
feita do zero em **Rust** com as APIs nativas do Windows (Win32, Direct2D, DirectComposition).
Leve, sem injetar código noutros programas e pensada para não atrapalhar jogos.

> **Estado: protótipo (Fase 0).** Funciona, mas ainda está cru: falta muito do visual do
> macOS 27 e várias funcionalidades. Ver [o plano por fases](#fases).

## O que já faz

- **Barra de menus** no topo de cada ecrã, com vidro desfocado e relógio; reserva o espaço no
  topo (as janelas maximizadas ficam por baixo).
- **Ícones em segundo plano** (o que o Windows mete na "setinha") na barra de menus, com clique
  esquerdo, direito e duplo a abrir os menus das próprias apps. Os que não estiverem na lista de
  `config.json` vão para uma seta com painel.
- **Dock** com as apps abertas; clicar traz para a frente, clicar de novo minimiza. Muda para o
  ecrã onde parares o rato na margem de baixo (como no Mac).
- **Jogos e ecrã inteiro**: no ecrã ocupado por um jogo (ecrã inteiro ou "borderless") ou vídeo,
  a barra e a Dock desaparecem; no outro ecrã continuam. Nunca roubam o foco (Alt+Tab intacto).
- **Segurança**: a barra de tarefas do Windows é escondida e reposta ao sair; um **vigilante**
  (`macshell-guard.exe`) repõe-na se o programa crashar ou bloquear.

Medido num HP OMEN 17 (Ryzen 9 8945HS, RTX 4060): **~59 MB de RAM, ~0% de CPU e GPU** em repouso.
Detalhes em [docs/fase0-resultados.md](docs/fase0-resultados.md).

## Atalho de emergência

**Ctrl + Alt + Shift + Q** fecha o MacShell e repõe a barra de tarefas do Windows.

## Compilar e correr

Requisitos: [Rust](https://rustup.rs) (toolchain MSVC) e Visual Studio Build Tools 2022 com o
componente "Desenvolvimento para desktop com C++".

```powershell
cargo test
cargo build --release
.\target\release\macshell.exe
```

Se a pasta do projeto tiver um caminho muito longo, o linker falha (`LNK1104`); nesse caso define
`CARGO_TARGET_DIR` para uma pasta curta (ex.: `C:\msb\target`).

Opções de diagnóstico: `macshell.exe --listar-ecras` e `macshell.exe --tray-teste`.

### Configuração (opcional)

`%APPDATA%\MacShell\config.json`:

```json
{ "tray_visiveis": ["Discord.exe", "windhawk.exe"] }
```

Sem este ficheiro, todos os ícones ficam à vista. Registos e estado ficam em `%LOCALAPPDATA%\MacShell\`.

### Testes ao vivo

`tools\testes\` tem os scripts usados para verificar no PC real (cliques, barra de tarefas, jogos).
**Escondem a barra de tarefas enquanto correm.** `tools\medir.ps1 -Segundos 300` mede RAM/CPU/GPU.

## Estrutura

| Pasta / ficheiro | O quê |
|---|---|
| `src/bin/macshell.rs` | programa principal (barras, Dock, eventos) |
| `src/bin/macshell-guard.rs` | vigilante que repõe a barra de tarefas |
| `src/ui/` | janela base com vidro, barra de menus, Dock |
| `src/tray/` | área de notificação própria (protocolo, lista, janela `Shell_TrayWnd`) |
| `src/taskbar.rs`, `src/estado.rs`, `src/guarda.rs` | esconder/repor a barra de tarefas com segurança |
| `src/jogo.rs` | deteção de jogos/ecrã inteiro por ecrã |
| `docs/specs/` | design aprovado |
| `docs/superpowers/plans/` | plano de implementação da Fase 0 |
| `docs/fase0-resultados.md` | resultados, medições e decisões |

## Fases

0. **Protótipo dos riscos** — feito (falta uma sessão de testes com jogos reais).
1. **Uso diário** — apps fixadas na Dock, Reciclagem, menu de contexto, robustez.
2. **Control Center** — Wi-Fi, Bluetooth, som, brilho, multimédia.
3. **Visual macOS 27** — Liquid Glass, animações, ícones, tamanhos e definições.
4. **Extras, se fizerem falta** — Spotlight, Launchpad, Finder.

## Notas

- Não usa código, ficheiros nem recursos de outros projetos (o WacOS foi só referência de
  problemas a evitar). Não inclui ícones nem fontes da Apple.
- O acrílico usa `SetWindowCompositionAttribute` (não documentado), apenas nas janelas do próprio
  MacShell.
