# Fase 0 — Resultados

PC: HP OMEN 17, Ryzen 9 8945HS, RTX 4060 Laptop (única GPU ativa), 32 GB.
Ecrãs reais (medidos em 2026-12-01): DISPLAY1 2560×1440 a 175% (principal, portátil);
DISPLAY2 1920×1080 a 100%, **posicionado por cima** do principal (top = −1080), não ao lado.

Legenda: OK · FALHOU · PENDENTE (precisa do utilizador; feito na sessão de testes da Task 8)

## Task 3 — Barra de menus com vidro

| Verificação | Resultado |
|---|---|
| Barra nos dois ecrãs, texto nítido em cada escala | OK (capturas de 175% e 100%) |
| Janelas maximizadas ficam por baixo da barra (AppBar) | OK |
| Vidro visível | OK com acrílico por "accent" (ver nota) |
| Mudar a escala de um ecrã com o protótipo a correr | PENDENTE |
| Desligar / voltar a ligar o monitor externo | PENDENTE |
| 5 min de uso normal sem bloqueios no `medicoes.log` | PENDENTE (25 s sem bloqueios até agora) |
| RAM / CPU em repouso | 45 MB; 0,39 s de CPU nos primeiros ~40 s (inclui arranque) |

Nota: o backdrop documentado do DWM (`DWMWA_SYSTEMBACKDROP_TYPE`) ficou **cinzento sólido**, porque
o Windows desliga-o em janelas inativas e a barra nunca fica ativa. Mesmo com
`DwmExtendFrameIntoClientArea(-1)`. Passou a usar-se o acrílico de `SetWindowCompositionAttribute`
(não documentado, no nosso próprio processo); o backdrop documentado fica como alternativa.

Nota: o processo demora alguns segundos a terminar depois de registar "saida" (provavelmente a
libertação do driver gráfico). Não afeta o vigilante (ver Task 4).

## Task 4 — Esconder/repor a barra de tarefas

| Verificação | Resultado |
|---|---|
| Arrancar: barra de tarefas desaparece | OK (117 ms) |
| Ctrl+Alt+Shift+Q repõe barra e áreas | OK (322 ms; área igual à original) |
| `taskkill /f` do processo principal → barra de volta em ≤ 6 s | OK (872 ms, pelo vigilante) |
| 60 s parado sem reaplicações de área | OK (0) depois da correção abaixo |
| Barra de menus reserva o topo nos dois ecrãs | OK (DISPLAY1 work.top=42, DISPLAY2 work.top=−1056) |
| Reiniciar o Explorer com o protótipo a correr | PENDENTE (fecha janelas do Explorer abertas; fazer com o utilizador) |

**Problema encontrado e corrigido:** definir a área de trabalho sem a reserva em baixo
(`SPI_SETWORKAREA`) gerou uma disputa com o Explorer: 101 reaplicações em 60 s (~1,6/s), o mesmo tipo
de problema do WacOS. Causa: o Explorer recalcula a área a partir das AppBars, incluindo a barra de
tarefas escondida. Correção: não reescrever a área; a reserva em baixo fica e passa a ser o espaço da
Dock (como no macOS com a Dock sempre visível). Custo: no ecrã sem Dock fica uma faixa vazia em baixo
(48 px a 100%). Sem ocultação automática.

## Task 5 — Ícones em segundo plano (critério de paragem da Fase 0)

| Verificação | Resultado |
|---|---|
| Apps já abertas registam os ícones sem reiniciar | **OK**: 11 ícones em < 4 s (Discord, Medal, G HUB, Process Lasso, Windhawk, ISLC, MSI Afterburner, SteelSeries GG, Bluetooth, volume, Claude) |
| App de 32 bits (MSI Afterburner) | OK (ícone recebido e desenhado) |
| Ícones desenhados com transparência nos dois ecrãs (175% e 100%) | OK |
| Clique direito, versão 0 (Discord) → menu da app por baixo do ícone, app em primeiro plano | OK |
| Clique direito, versão 4 (Windhawk) → menu da app no sítio certo | OK |
| Clique (G HUB) → app em primeiro plano | OK |
| Seta com config `tray_visiveis` → painel com vidro e os restantes ícones | OK |
| Duplo clique no Steam | PENDENTE (Steam não estava aberto) |
| Fechar uma app → ícone desaparece; abrir → reaparece | PENDENTE (exige fechar apps do utilizador) |
| Reiniciar o Explorer: ícones reaparecem, Win+E e Iniciar funcionam | PENDENTE (com o utilizador) |
| Notificações do Windows continuam a aparecer | PENDENTE |
| RAM com a área de notificação | 46 MB |

**Veredicto do critério de paragem: passa.** Ícones existentes aparecem e os cliques abrem os menus
das apps (versões 0 e 4), sem injetar nada noutros processos.

**Bugs encontrados nos testes e corrigidos (com teste):**
1. O vigilante de uma execução anterior (ainda a terminar) lia o `estado.json` de uma execução nova e
   repunha a barra de tarefas com o protótipo a correr. Agora só repõe o estado do pid que vigia
   (`estado_e_do_vigiado`).
2. Ao sair, repor a barra de tarefas encontrava a nossa própria janela `Shell_TrayWnd` (mesma classe)
   e deixava a do Explorer escondida. Agora só se mexe em janelas do `explorer.exe` (`e_do_explorer`).
   A barra de tarefas do utilizador ficou escondida uns segundos durante este teste e foi reposta à mão.

## Task 6 — Dock mínima

| Verificação | Resultado |
|---|---|
| Dock no ecrã principal com as apps abertas e ponto por baixo | OK (Chrome, Claude, Discord, Spotify, Explorador) |
| Vidro e cantos arredondados | OK |
| Rato parado na margem inferior do outro ecrã ~¼ s → Dock muda (com deslize no compositor) | OK (DISPLAY1 → DISPLAY2 → DISPLAY1) |
| Clique: traz para a frente; clique na app já à frente → minimiza; novo clique → repõe | OK |
| Listar apps no thread da interface | 27 ms só no arranque; depois < 5 ms (não registado) |
| Sem bloqueios no `medicoes.log` | OK |
| RAM | 54 MB |
| Abrir/fechar apps atualiza a Dock em ≤ 0,5 s | PENDENTE (sessão com o utilizador) |
| Desligar o monitor com a Dock nele → volta ao principal | PENDENTE (sessão com o utilizador) |

Nota sobre o tamanho: a Dock ocupa a faixa que a barra de tarefas escondida reserva em baixo
(48 px lógicos), por isso é mais baixa do que a do macOS (≈ 64). Afinação na Fase 3.

**Aviso para o utilizador — disposição dos ecrãs:** o monitor externo está configurado **por cima**
do ecrã do portátil e a margem inferior dele coincide com o topo do principal. O rato atravessa essa
margem em vez de parar nela, por isso chamar a Dock para o monitor externo exige parar o rato
exatamente na última linha. Com o monitor "ao lado" (como o utilizador o descreveu), funciona como no
Mac. A disposição muda-se em Definições › Sistema › Ecrã.

## Task 7 — Jogos e ecrã inteiro

Teste com uma janela "borderless" a ocupar um ecrã inteiro (simula um jogo):

| Verificação | Resultado |
|---|---|
| Janela borderless no externo → barra do externo some, a do principal fica | OK |
| Alt+Tab para fora → barra volta; Alt+Tab de volta → some outra vez (à primeira) | OK |
| Mover a janela para o principal → troca o ecrã escondido (deteção pelo LOCATIONCHANGE só do processo da frente) | OK |
| Fechar → tudo volta | OK |
| Nunca ativa nem rouba o foco | OK (janelas WS_EX_NOACTIVATE; nunca SetForegroundWindow por iniciativa própria) |
| CS2, EA FC 27, Minecraft (janela e F11), vídeo em ecrã inteiro no browser | PENDENTE (sessão com o utilizador) |
| Nenhum aviso de anti-cheat | PENDENTE (sessão com o utilizador) |
