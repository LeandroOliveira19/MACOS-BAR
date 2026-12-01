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
