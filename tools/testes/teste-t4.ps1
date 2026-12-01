. "$PSScriptRoot\ui.ps1"
$ErrorActionPreference = 'Continue'
$log = "$env:LOCALAPPDATA\MacShell\medicoes.log"
Remove-Item $log -ErrorAction SilentlyContinue
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class K {
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte sc, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int l,t,r,b; }
  [DllImport("user32.dll")] public static extern bool SystemParametersInfo(uint a, uint p, ref RECT r, uint f);
}
'@
[K]::SetProcessDpiAwarenessContext([IntPtr](-4)) | Out-Null
function Barra { [K]::IsWindowVisible([K]::FindWindow("Shell_TrayWnd", $null)) }
function Area { $r = New-Object K+RECT; [K]::SystemParametersInfo(0x30, 0, [ref]$r, 0) | Out-Null; "$($r.l),$($r.t),$($r.r),$($r.b)" }
function Esperar-Barra([bool]$visivel, [int]$maxMs) {
  $sw = [Diagnostics.Stopwatch]::StartNew()
  while ($sw.ElapsedMilliseconds -lt $maxMs) { if ((Barra) -eq $visivel) { return $sw.ElapsedMilliseconds }; Start-Sleep -Milliseconds 100 }
  return -1
}

"ANTES: barra visivel=$(Barra) area principal=$(Area)"
$p = Start-Process "$T\macshell.exe" -PassThru -WindowStyle Hidden
$ms = Esperar-Barra $false 5000
"1) arranque: barra escondida em $ms ms; area principal=$(Area); vigilante=$([bool](Get-Process macshell-guard -EA SilentlyContinue))"
Start-Sleep -Seconds 60
"2) 60 s parado: reaplicacoes de area = $((Select-String -Path $log -Pattern 'area reaplicada' -EA SilentlyContinue | Measure-Object).Count) (inclui as do arranque)"
Select-String -Path $log -Pattern 'area reaplicada' -EA SilentlyContinue | ForEach-Object { "   " + $_.Line }
# Ctrl+Alt+Shift+Q
foreach ($k in 0x11, 0x12, 0x10, 0x51) { [K]::keybd_event($k, 0, 0, [UIntPtr]::Zero) }
foreach ($k in 0x51, 0x10, 0x12, 0x11) { [K]::keybd_event($k, 0, 2, [UIntPtr]::Zero) }
$ms = Esperar-Barra $true 8000
"3) atalho de emergencia: barra de volta em $ms ms; area principal=$(Area); estado.json existe=$(Test-Path "$env:LOCALAPPDATA\MacShell\estado.json")"
Start-Sleep -Seconds 6
"   processos restantes: macshell=$([bool](Get-Process macshell -EA SilentlyContinue)) guard=$([bool](Get-Process macshell-guard -EA SilentlyContinue))"

$p = Start-Process "$T\macshell.exe" -PassThru -WindowStyle Hidden
$null = Esperar-Barra $false 5000
Start-Sleep -Seconds 3
taskkill /f /im macshell.exe | Out-Null
$ms = Esperar-Barra $true 15000
"4) crash forcado (taskkill /f): barra de volta em $ms ms; area principal=$(Area); estado.json existe=$(Test-Path "$env:LOCALAPPDATA\MacShell\estado.json")"
Start-Sleep -Seconds 2
"   guard terminou=$(-not [bool](Get-Process macshell-guard -EA SilentlyContinue))"
"--- log ---"
Get-Content $log
