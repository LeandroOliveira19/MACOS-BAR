. "$PSScriptRoot\ui.ps1"
$ErrorActionPreference = 'Continue'
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Q { [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
[DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
[DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr p, IntPtr a, string c, string t);
[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid); }
'@
[Q]::SetProcessDpiAwarenessContext([IntPtr](-4)) | Out-Null
function BarraExplorer {
  $h=[IntPtr]::Zero
  while (($h=[Q]::FindWindowEx([IntPtr]::Zero,$h,"Shell_TrayWnd",$null)) -ne [IntPtr]::Zero) {
    $p=0; [Q]::GetWindowThreadProcessId($h,[ref]$p) | Out-Null
    if ((Get-Process -Id $p).ProcessName -eq 'explorer') { return [Q]::IsWindowVisible($h) } }
  return $null
}
function Fechar { $h=[Q]::FindWindow("MacShellJanela","MacShell principal"); [Q]::PostMessage($h,0x10,[IntPtr]::Zero,[IntPtr]::Zero) | Out-Null }
function Cap($n,$x,$y,$w,$hh) { $b=New-Object System.Drawing.Bitmap $w,$hh; $g=[System.Drawing.Graphics]::FromImage($b); $g.CopyFromScreen($x,$y,0,0,(New-Object System.Drawing.Size $w,$hh)); $b.Save("$out\$n.png") }
function Clique($x,$y) { [Q]::SetCursorPos($x,$y) | Out-Null; Start-Sleep -Milliseconds 150; [Q]::mouse_event(2,0,0,0,[UIntPtr]::Zero); [Q]::mouse_event(4,0,0,0,[UIntPtr]::Zero) }

Remove-Item "$env:LOCALAPPDATA\MacShell\medicoes.log" -EA SilentlyContinue
$p = Start-Process "$T\macshell.exe" -PassThru -WindowStyle Hidden
Start-Sleep 4
"1) a correr: barra do Explorer visivel=$(BarraExplorer)"
Clique 2350 21
Start-Sleep -Milliseconds 700
Cap "t5-painel" 1660 0 900 160
Clique 2350 21
Start-Sleep -Milliseconds 400
Fechar
Start-Sleep -Milliseconds 300
# arranque imediato de uma nova execucao enquanto a anterior ainda termina
$p2 = Start-Process "$T\macshell.exe" -PassThru -WindowStyle Hidden
Start-Sleep 9
"2) nova execucao 9 s depois de fechar a anterior: barra do Explorer visivel=$(BarraExplorer) (esperado False)"
Fechar
$sw=[Diagnostics.Stopwatch]::StartNew(); while ((Get-Process macshell,macshell-guard -EA SilentlyContinue) -and $sw.ElapsedMilliseconds -lt 15000) { Start-Sleep -Milliseconds 200 }
"3) depois de fechar: barra do Explorer visivel=$(BarraExplorer) (esperado True); processos terminaram em $($sw.ElapsedMilliseconds) ms"
"--- log"; Get-Content "$env:LOCALAPPDATA\MacShell\medicoes.log"

