# Funções de teste da interface (dot-source: . ui.ps1)
Add-Type -AssemblyName System.Drawing
if (-not ('UI' -as [type])) {
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class UI { [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
[DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte sc, uint f, UIntPtr e);
[DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
[DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr p, IntPtr a, string c, string t);
[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
[DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid); }
'@
}
[UI]::SetProcessDpiAwarenessContext([IntPtr](-4)) | Out-Null
# Base dos testes: binários em $env:MACSHELL_BIN ou na pasta release do cargo; capturas em %TEMP%\macshell-testes.
if (-not $global:T) {
  $global:T = if ($env:MACSHELL_BIN) { $env:MACSHELL_BIN } else { Join-Path ((cargo metadata --format-version 1 --no-deps --manifest-path "$PSScriptRoot\..\..\Cargo.toml" | ConvertFrom-Json).target_directory) 'release' }
}
$global:out = Join-Path $env:TEMP 'macshell-testes'
New-Item -ItemType Directory -Force $global:out | Out-Null
function Cap($n,$x,$y,$w,$hh) { $b=New-Object System.Drawing.Bitmap $w,$hh; $g=[System.Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($x,$y,0,0,(New-Object System.Drawing.Size $w,$hh)); $b.Save("$out\$n.png") }
function CliqueEsq($x,$y) { [UI]::SetCursorPos($x,$y) | Out-Null; Start-Sleep -Milliseconds 150; [UI]::mouse_event(2,0,0,0,[UIntPtr]::Zero); [UI]::mouse_event(4,0,0,0,[UIntPtr]::Zero) }
function CliqueDir($x,$y) { [UI]::SetCursorPos($x,$y) | Out-Null; Start-Sleep -Milliseconds 150; [UI]::mouse_event(8,0,0,0,[UIntPtr]::Zero); [UI]::mouse_event(16,0,0,0,[UIntPtr]::Zero) }
function Tecla($vk) { [UI]::keybd_event($vk,0,0,[UIntPtr]::Zero); [UI]::keybd_event($vk,0,2,[UIntPtr]::Zero) }
function Emergencia { foreach ($k in 0x11,0x12,0x10,0x51) { [UI]::keybd_event($k,0,0,[UIntPtr]::Zero) }; foreach ($k in 0x51,0x10,0x12,0x11) { [UI]::keybd_event($k,0,2,[UIntPtr]::Zero) } }
function Frente { $fg=[UI]::GetForegroundWindow(); $p=0; [UI]::GetWindowThreadProcessId($fg,[ref]$p) | Out-Null; (Get-Process -Id $p).ProcessName }
function Fechar { $h=[UI]::FindWindow("MacShellJanela","MacShell principal"); [UI]::PostMessage($h,0x10,[IntPtr]::Zero,[IntPtr]::Zero) | Out-Null }
function EsperarSaida { $sw=[Diagnostics.Stopwatch]::StartNew(); while ((Get-Process macshell,macshell-guard -EA SilentlyContinue) -and $sw.ElapsedMilliseconds -lt 15000) { Start-Sleep -Milliseconds 200 }; $sw.ElapsedMilliseconds }
function BarraExplorer {
  $h=[IntPtr]::Zero
  while (($h=[UI]::FindWindowEx([IntPtr]::Zero,$h,"Shell_TrayWnd",$null)) -ne [IntPtr]::Zero) {
    $p=0; [UI]::GetWindowThreadProcessId($h,[ref]$p) | Out-Null
    if ((Get-Process -Id $p).ProcessName -eq 'explorer') { return [UI]::IsWindowVisible($h) } }
  return $null
}
