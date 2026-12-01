. "$PSScriptRoot\ui.ps1"
Add-Type -AssemblyName System.Windows.Forms
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class W7 { [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr p, IntPtr a, string c, string t);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
[StructLayout(LayoutKind.Sequential)] public struct RECT { public int l,t,r,b; }
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r); }
'@
function BarrasVisiveis {
  $pidMs = (Get-Process macshell).Id; $res = @()
  $h=[IntPtr]::Zero
  while (($h=[W7]::FindWindowEx([IntPtr]::Zero,$h,"MacShellJanela","MacShell")) -ne [IntPtr]::Zero) {
    $r = New-Object W7+RECT; [W7]::GetWindowRect($h,[ref]$r) | Out-Null
    $alt = $r.b - $r.t
    if ($r.t -eq 0 -or $r.t -eq -1080) { $ecra = if ($r.t -lt 0) { 'D2' } else { 'D1' }; if ($alt -lt 60) { $res += "barra-$ecra=" + [W7]::IsWindowVisible($h) } }
  }
  $res -join ' '
}
Remove-Item "$env:LOCALAPPDATA\MacShell\medicoes.log" -EA SilentlyContinue
$p = Start-Process "$T\macshell.exe" -PassThru -WindowStyle Hidden
Start-Sleep 4
"0) antes: $(BarrasVisiveis)"
$f = New-Object System.Windows.Forms.Form
$f.FormBorderStyle = 'None'; $f.StartPosition = 'Manual'; $f.BackColor = 'DarkGreen'; $f.Text = 'Jogo de teste'
$f.Bounds = New-Object System.Drawing.Rectangle 314, -1080, 1920, 1080
$f.Show(); $f.Activate(); [W7]::SetForegroundWindow($f.Handle) | Out-Null
for ($i=0; $i -lt 10; $i++) { [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 50 }
"1) jogo borderless no D2 à frente ($(Frente)): $(BarrasVisiveis)"
# Alt+Tab
[UI]::keybd_event(0x12,0,0,[UIntPtr]::Zero); [UI]::keybd_event(0x09,0,0,[UIntPtr]::Zero); [UI]::keybd_event(0x09,0,2,[UIntPtr]::Zero); [UI]::keybd_event(0x12,0,2,[UIntPtr]::Zero)
for ($i=0; $i -lt 10; $i++) { [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 50 }
"2) depois de Alt+Tab (à frente: $(Frente)): $(BarrasVisiveis)"
# voltar ao jogo com Alt+Tab
[UI]::keybd_event(0x12,0,0,[UIntPtr]::Zero); [UI]::keybd_event(0x09,0,0,[UIntPtr]::Zero); [UI]::keybd_event(0x09,0,2,[UIntPtr]::Zero); [UI]::keybd_event(0x12,0,2,[UIntPtr]::Zero)
for ($i=0; $i -lt 10; $i++) { [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 50 }
"3) Alt+Tab de volta (à frente: $(Frente)): $(BarrasVisiveis)"
# o mesmo jogo no ecrã principal (175%)
$f.Bounds = New-Object System.Drawing.Rectangle 0, 0, 2560, 1440
for ($i=0; $i -lt 10; $i++) { [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 50 }
"4) jogo movido para o D1: $(BarrasVisiveis)"
$f.Close(); $f.Dispose()
for ($i=0; $i -lt 6; $i++) { [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 50 }
"5) jogo fechado: $(BarrasVisiveis)"
"--- log"; Get-Content "$env:LOCALAPPDATA\MacShell\medicoes.log" | Select-String "ocupados|BLOQUEIO"
