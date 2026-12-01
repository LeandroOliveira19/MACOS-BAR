# Interface estilo macOS para Windows 11 — Design

Data: 2026-12-01 · Estado: rascunho para aprovação · Nome do projeto: provisório ("MacShell")

## 1. Intenção e porquê

O utilizador gosta do **estilo e da subtileza do macOS** e quer tê-los no Windows 11 como **interface
definitiva**: completa nas partes que usa todos os dias, **leve** e **estável**, sem prejudicar os jogos.

Avaliámos o WacOS (renzyxx/WacOS): é o mais completo, mas tem 2 semanas, bloqueios de interface
conhecidos, alertas de antivírus, injeta uma DLL noutras apps e tem licença que proíbe adaptar o código.
O MyDockFinder é maduro mas fechado e não cobre tudo. Decisão do utilizador: **fazer do zero**,
específico para o PC dele, evitando os problemas observados nesses projetos.

**Regra de originalidade:** não se copia código, shaders nem ficheiros do WacOS (licença). Os projetos
servem apenas como lista de problemas a evitar. Código de terceiros só com licença permissiva (MIT,
Apache-2.0, etc.) e com o aviso de licença mantido.

## 2. O PC alvo

- HP OMEN 17 (portátil), Ryzen 9 8945HS, 32 GB RAM, SSD NVMe.
- **Só a RTX 4060 Laptop está ativa** (gráfica integrada desativada na BIOS): interface e jogos
  partilham a mesma GPU.
- Windows 11 Pro 25H2 (build 26200).
- **Dois ecrãs**: ecrã do portátil + **1 monitor externo ao lado**. Principal a 2560×1440 @ 240 Hz.
  Escala do Windows a **125% / 150%** (pode diferir entre ecrãs).
- Usa pouco a bateria, mas quer um modo poupado.
- Tem o **Windhawk** instalado; desliga os mods que se sobreponham quando esta interface os substituir.
- Jogos: **EA FC 27, CS2, Minecraft, ports da Sony, League of Legends** (raro). Vários têm anti-cheat
  (EA Javelin, VAC/FACEIT possível, Vanguard).

## 3. Objetivos

O que o utilizador usa todos os dias e tem de existir na primeira versão utilizável:

1. **Barra de menus** no topo, em **ambos os ecrãs** (como no Mac):
   - à esquerda: menu da maçã/sistema e nome da app ativa;
   - à direita: **ícones das apps em segundo plano** (substitui a "setinha" do Windows), relógio,
     indicadores de Wi-Fi, som, bateria e botão do **Control Center**.
   - Ícones em segundo plano: os que o utilizador escolher ficam à vista; os restantes juntam-se numa
     pequena seta. Clique esquerdo, direito e duplo têm de funcionar como no Windows (menus das apps).
2. **Dock** no lugar da barra de tarefas:
   - apps fixadas + apps abertas (ponto por baixo), clicar para abrir/focar/alternar janelas,
     menu de contexto (abrir, fixar, sair), Reciclagem.
   - **Uma única Dock que muda para o ecrã onde o utilizador a chama** (encostar o rato à margem
     inferior desse ecrã), como no Mac.
   - Ampliação ao passar o rato (opcional), ocultação automática (opcional).
3. **Control Center** no lugar do painel de Wi-Fi/Bluetooth do Windows:
   Wi-Fi (ligar/desligar, escolher rede), Bluetooth (ligar/desligar, dispositivos), volume e
   dispositivo de saída, brilho do ecrã do portátil, modo escuro, reprodução multimédia em curso.
4. **Visual macOS 27** (Liquid Glass), subtil e coerente, com tema claro/escuro a seguir o Windows.
5. **Jogos intocados**: ver secção 6.
6. **Leve e fluido**: ver secção 7.

## 4. Não-objetivos (por agora)

- Finder próprio, Spotlight, Launchpad, Mission Control, Notification Center, widgets: **fases
  posteriores, só se fizerem falta**. O Explorador do Windows continua a ser o gestor de ficheiros.
- Botões "semáforo" do Mac nas janelas de outras apps (exigiria injetar código noutros processos).
- Menus reais da app ativa na barra de menus (Ficheiro, Editar…): a maioria das apps modernas não os
  expõe de forma fiável. Primeira versão mostra só o nome da app e um menu básico (Sobre / Ocultar /
  Sair). Reavaliar mais tarde.
- Animação "génio" ao minimizar: usa-se a animação do Windows na primeira versão.
- Substituir o explorer.exe como shell do sistema. O Explorer continua a correr por baixo.
- Distribuir a outras pessoas. É para este PC.

## 5. Anti-objetivos (falhou, mesmo que "funcione")

- Baixar FPS ou causar stutter em jogos, ou provocar reações de anti-cheat.
- Deixar o PC **sem barra de tarefas** depois de um crash ou de fechar a interface.
- Bloqueios da interface (qualquer pausa visível da Dock/barra).
- Atrasos de entrada (rato/teclado) causados por hooks globais.
- Apagar, mover ou alterar ficheiros do utilizador.
- Enviar dados para a internet sem o utilizador saber.

## 6. Jogos e anti-cheat (restrições duras)

- **Nada é injetado em nenhum processo.** Sem DLLs, sem hooks de janelas noutros processos
  (`SetWindowsHookEx` com hooks globais de DLL), sem leitura de memória de outros processos.
- Evitar hooks globais de baixo nível de teclado/rato (`WH_KEYBOARD_LL`/`WH_MOUSE_LL`). Atalhos via
  `RegisterHotKey`. Margens do ecrã detetadas pelas próprias janelas da interface (zonas finas).
- **Deteção de jogo / ecrã inteiro** por ecrã: `SHQueryUserNotificationState` e janela em primeiro plano
  a cobrir o monitor inteiro (inclui "borderless"). Nesse ecrã: barra e Dock escondem-se, nunca roubam o
  foco, não ficam por cima. No outro ecrã continuam disponíveis com efeitos reduzidos.
- **Alt+Tab e Win+Tab** do Windows continuam a funcionar (problema conhecido do WacOS, issue #360).
- Com jogo em primeiro plano: zero animações contínuas, zero trabalho de GPU da interface.

## 7. Leveza e estabilidade (metas a medir)

Metas iniciais (são metas, não garantias; medidas no PC alvo):

| Métrica | Meta |
|---|---|
| RAM total da interface | < 120 MB |
| CPU em repouso | ~0% (sem polling; tudo por eventos) |
| GPU em repouso / com jogo à frente | 0 |
| Animações | ao ritmo do ecrã (240 Hz no principal), sem frames perdidos visíveis |
| Bloqueios da interface | nenhum > 50 ms |
| Arranque até estar utilizável | < 2 s após o login |

Regras de construção para lá chegar:
- O **thread da interface nunca bloqueia**: enumeração de apps, ícones, Wi-Fi, Bluetooth, áudio,
  ficheiros e qualquer chamada lenta correm noutros threads e devolvem resultados por mensagem.
- Efeito de vidro: primeiro o **backdrop do próprio Windows/DWM** (acrílico), que é barato. Efeitos
  próprios de refração só se as medições o permitirem; desligam-se com jogo à frente, na bateria e em
  "reduzir transparência".
- **Modo poupado** automático na bateria/Poupança de energia: menos efeitos, animações mais curtas.
- Um **vigilante** (processo pequeno separado) repõe a barra de tarefas do Windows se a interface
  crashar ou bloquear; atalho de emergência para sair e repor tudo.

## 8. Ecrãs e escala

- Per-Monitor DPI Aware v2: cada ecrã usa a sua escala (125%/150%); tudo nítido ao mudar de ecrã.
- Barra de menus em cada ecrã reserva o espaço no topo (AppBar), para janelas maximizadas não ficarem
  por baixo.
- A Dock **não muda a área de trabalho em cada movimento** (evitar o problema do WacOS em que a área de
  trabalho mudava várias vezes por segundo). Decisão do comportamento exato de reserva de espaço da
  Dock: ao construtor, medindo.
- Ligar/desligar o monitor externo, mudar escala ou resolução: a interface reajusta-se sem reiniciar.
- Tamanho da Dock ajustável à parte da escala.

## 9. Abordagens consideradas

| | Abordagem | Prós | Contras |
|---|---|---|---|
| **A (escolhida)** | **Rust + APIs nativas do Windows** (Win32, Direct2D/DirectWrite, DirectComposition, WinRT via `windows-rs`) | Muito leve, controlo total das animações e do ritmo de frames, evita muitos erros de memória | Controlos desenhados quase de raiz, avança mais devagar |
| B | C# / .NET (WinUI/WPF) | Desenvolvimento mais rápido, muitos controlos prontos | Mais RAM; pausas do GC exigem cuidado nas animações |
| C | Tauri (Rust + interface web/WebView2) | Visual fácil de ajustar | Vários processos WebView2 e mais memória; vidro sobre o ambiente de trabalho mais difícil |

O utilizador escolheu **A**. Também foram afastados: adaptar o WacOS (licença), usar o MyDockFinder
(fechado, incompleto), juntar várias ferramentas (o utilizador quer uma solução única).

## 10. Decisões técnicas já tomadas

- Linguagem **Rust**, crate **`windows`** (windows-rs) para Win32/COM/WinRT.
- Desenho com **Direct2D + DirectWrite** sobre **DirectComposition**; sincronização com o compositor.
- Um processo principal (barra + Dock + Control Center) e um processo vigilante. Nada de serviços nem
  drivers; corre com os direitos normais do utilizador; arranque no login por tarefa agendada ou
  `HKCU\...\Run`.
- Configuração num ficheiro legível em `%APPDATA%` (apps fixadas, ícones à vista, tamanhos, tema).
- Interface em **português de Portugal**.
- **Fontes e ícones**: o utilizador pode instalar o SF Pro por conta própria (licença da Apple); por
  omissão usa-se uma fonte livre semelhante. Ícones das apps são os delas, como no Mac.
- **Sem acessos à internet** na primeira versão (sem verificação de atualizações).
- Coexistência com o Windhawk: documentar que mods desligar (os que mexem na barra de tarefas).

### Decisões tomadas pelo Claude (o utilizador pode corrigir)

- **Tecla Windows**: continua a abrir o menu Iniciar e a pesquisa do Windows. O menu da maçã tem
  Desligar, Reiniciar, Suspender, Bloquear, Definições do Windows e "Sobre este PC".
- **Notificações**: continuam a ser as do Windows.
- **Barra de tarefas do Windows**: escondida enquanto a interface corre (não em ocultação automática,
  que causava o problema da área de trabalho no WacOS) e reposta ao sair, ao crashar e ao desinstalar.
- **Dock**: em baixo por omissão; esquerda/direita como opção mais tarde.
- **Apps fixadas iniciais**: importadas das fixadas na barra de tarefas atual.
- **Relógio**: clicar abre o calendário do Windows numa primeira fase.

## 11. Plano por fases

**Fase 0 — Protótipo dos riscos** (código descartável ou base, decidido no fim da fase). Responde a:
1. **Ícones em segundo plano**: conseguimos receber os ícones das apps (registando uma janela de área de
   notificação própria e reencaminhando ao Explorer, técnica usada por shells alternativas como Cairo e
   RetroBar), mostrá-los e passar cliques/menus? Inclui apps que já estavam abertas antes de arrancar.
2. **Dois ecrãs**: barra em ambos, Dock a mudar de ecrã, escalas 125%/150%.
3. **Jogos**: esconder no ecrã do jogo, Alt+Tab intacto, testado com CS2 e EA FC 27 (e um jogo
   "borderless").
4. **Consumo**: RAM, CPU, GPU e fluidez a 240 Hz com vidro do DWM.
5. **Esconder e repor a barra de tarefas do Windows** com segurança (incluindo crash e reinício do
   Explorer).

**Critério de paragem:** se o ponto 1 não funcionar de forma fiável, parar e rever o design com o
utilizador antes de continuar.

**Fase 1 — Uso diário**: barra de menus + Dock + ícones em segundo plano, estáveis; substitui a barra
de tarefas no dia a dia.

**Fase 2 — Control Center** completo (secção 3, ponto 3).

**Fase 3 — Visual macOS 27**: afinação do Liquid Glass, animações, ícones do sistema, cursores,
tema claro/escuro, definições numa janela própria.

**Fase 4 — Extras, só se fizerem falta**: Spotlight, Launchpad, Finder, Mission Control.

Cada fase tem de ficar **usável e medida** antes da seguinte.

## 12. Ferramentas necessárias no PC

- Rust (rustup, toolchain MSVC) e **Visual Studio Build Tools 2022** com C++ (linker e Windows SDK).
  Hoje não estão instalados; a instalação é feita com confirmação do utilizador.
- Git (já instalado).

## 13. Riscos conhecidos

- A área de notificação depende de comportamentos não documentados do Windows; uma atualização pode
  parti-la.
- Antivírus podem desconfiar de um executável novo e não assinado.
- Anti-cheat: sem injeção o risco é baixo, mas não é zero; testar jogo a jogo.
- O "visual macOS 27" depende de referências: recolher imagens oficiais antes da Fase 3.

## 14. Deixado ao construtor

- Estrutura do código, organização em módulos, crates auxiliares (com licença permissiva).
- Comportamento exato de reserva de espaço da Dock, temporizações de animação, limiares de deteção.
- Formato do ficheiro de configuração.
- Ferramentas de medição (ex.: contadores do Windows, PresentMon para FPS).
