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
libertação do driver gráfico). A observar na Task 4 (vigilante).
