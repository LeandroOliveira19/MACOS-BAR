# Mede RAM, CPU e GPU do MacShell durante N segundos (amostra a cada segundo).
# Uso: powershell -ExecutionPolicy Bypass -File tools\medir.ps1 -Segundos 300
param([int]$Segundos = 60)

$nucleos = [Environment]::ProcessorCount
$nomes = 'macshell', 'macshell-guard'
$amostras = @()
$cpuAntes = @{}
foreach ($n in $nomes) { $p = Get-Process $n -ErrorAction SilentlyContinue; if ($p) { $cpuAntes[$n] = $p.TotalProcessorTime.TotalSeconds } }
if (-not (Get-Process macshell -ErrorAction SilentlyContinue)) { Write-Error 'O MacShell não está a correr.'; exit 1 }
$pidMs = (Get-Process macshell).Id

$t0 = Get-Date
for ($i = 0; $i -lt $Segundos; $i++) {
    Start-Sleep -Seconds 1
    $ram = 0
    foreach ($n in $nomes) { $p = Get-Process $n -ErrorAction SilentlyContinue; if ($p) { $ram += $p.WorkingSet64 } }
    $amostras += $ram / 1MB
}
$dur = ((Get-Date) - $t0).TotalSeconds
$cpu = 0
foreach ($n in $nomes) { $p = Get-Process $n -ErrorAction SilentlyContinue; if ($p -and $cpuAntes.ContainsKey($n)) { $cpu += $p.TotalProcessorTime.TotalSeconds - $cpuAntes[$n] } }

# GPU: utilização dos motores gráficos atribuída ao processo (contadores do Windows).
$gpu = 0
try {
    $c = Get-Counter "\GPU Engine(pid_${pidMs}_*)\Utilization Percentage" -SampleInterval 1 -MaxSamples 5 -ErrorAction Stop
    $gpu = ($c.CounterSamples | Measure-Object CookedValue -Sum).Sum / 5
} catch { $gpu = -1 }

$m = $amostras | Measure-Object -Average -Maximum
"Duração:        {0:N0} s" -f $dur
"RAM (2 proc.):  média {0:N1} MB, máx. {1:N1} MB" -f $m.Average, $m.Maximum
"CPU:            {0:N3} % (média, normalizada a {1} threads lógicos)" -f (100 * $cpu / $dur / $nucleos), $nucleos
if ($gpu -ge 0) { "GPU:            {0:N2} % (média de 5 s, todos os motores)" -f $gpu } else { "GPU:            contador indisponível" }
