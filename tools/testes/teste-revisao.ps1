. "$PSScriptRoot\ui.ps1"
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class R { [StructLayout(LayoutKind.Sequential)] public struct RECT { public int l,t,r,b; }
[DllImport("user32.dll")] public static extern bool SystemParametersInfo(uint a, uint p, ref RECT r, uint f); }
'@
function Area { $r = New-Object R+RECT; [R]::SystemParametersInfo(0x30,0,[ref]$r,0) | Out-Null; "$($r.l),$($r.t),$($r.r),$($r.b)" }
$log = "$env:LOCALAPPDATA\MacShell\medicoes.log"
Remove-Item $log -EA SilentlyContinue
$antes = Area
"ANTES: area=$antes barra=$(BarraExplorer)"

# 1) Instância única: duas arrancadas seguidas -> só uma fica.
Start-Process "$T\macshell.exe" -WindowStyle Hidden; Start-Sleep 3
Start-Process "$T\macshell.exe" -WindowStyle Hidden; Start-Sleep 2
"1) processos macshell a correr: $((Get-Process macshell -EA SilentlyContinue | Measure-Object).Count) (esperado 1); barra=$(BarraExplorer)"
Fechar; $ms = EsperarSaida
"   depois de fechar: area=$(Area) (igual a antes: $((Area) -eq $antes)); barra=$(BarraExplorer)"

# 2) Vigilante em falta -> não esconde a barra.
Rename-Item "$T\macshell-guard.exe" "macshell-guard.exe.bak"
Start-Process "$T\macshell.exe" -WindowStyle Hidden; Start-Sleep 3
"2) sem vigilante: macshell a correr=$([bool](Get-Process macshell -EA SilentlyContinue)) (esperado False); barra=$(BarraExplorer) (esperado True)"
Rename-Item "$T\macshell-guard.exe.bak" "macshell-guard.exe"

# 3) Crash forçado continua a repor.
Start-Process "$T\macshell.exe" -WindowStyle Hidden; Start-Sleep 3
taskkill /f /im macshell.exe | Out-Null
$sw=[Diagnostics.Stopwatch]::StartNew(); while (-not (BarraExplorer) -and $sw.ElapsedMilliseconds -lt 10000) { Start-Sleep -Milliseconds 100 }
"3) crash: barra de volta em $($sw.ElapsedMilliseconds) ms; area=$(Area)"
Start-Sleep 3
"--- log"; Get-Content $log | Select-String "instancia|vigilante|reposta|escondida|saida|perdido"
