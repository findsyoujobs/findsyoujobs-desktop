# Starts the app, closes its window as a person does, waits, and starts it again.
# It counts the starts that end with WebView2's 0x800700AA.
param([string]$App, [int[]]$Waits = @(0, 100, 250, 500, 1000, 2000), [int]$Rounds = 12)
$ErrorActionPreference = 'Stop'
function Browsers { @(Get-Process msedgewebview2 -ErrorAction SilentlyContinue).Count }
function Open([string]$log) {
  $p = Start-Process -FilePath $App -NoNewWindow -PassThru -RedirectStandardError $log -RedirectStandardOutput "$log.out"
  $null = $p.Handle
  $began = [Diagnostics.Stopwatch]::StartNew(); $shown = -1
  while (-not $p.HasExited -and $began.ElapsedMilliseconds -lt 60000) {
    $p.Refresh()
    if ($shown -lt 0 -and $p.MainWindowTitle -eq 'Finds you jobs' -and (Browsers) -ge 3) { $shown = $began.ElapsedMilliseconds }
    if ($shown -ge 0 -and $began.ElapsedMilliseconds -gt $shown + 700) { break }
    Start-Sleep -Milliseconds 20
  }
  $script:shows += $shown
  $p
}
New-Item -ItemType Directory -Force runs | Out-Null
$script:shows = @()
$first = Open "runs/first.log"
if ($first.HasExited) { Get-Content runs/first.log; throw "the first start failed" }
Write-Output "RESULT the window is called '$($first.MainWindowTitle)', with $(Browsers) WebView2 processes"
$null = $first.CloseMainWindow(); $first.WaitForExit()
Start-Sleep -Seconds 5
foreach ($wait in $Waits) {
  $refused = 0; $other = 0; $ends = @(); $leaves = @()
  foreach ($round in 1..$Rounds) {
    $a = Open "runs/$wait-$round-a.log"
    if ($a.HasExited) { $other++; Start-Sleep -Seconds 5; continue }
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $null = $a.CloseMainWindow(); $a.WaitForExit()
    $ends += $clock.ElapsedMilliseconds
    if ($wait -gt 0) { Start-Sleep -Milliseconds $wait }
    $left = Browsers
    $b = Open "runs/$wait-$round-b.log"
    if ($b.HasExited) {
      if (Select-String -Quiet -Path "runs/$wait-$round-b.log" -Pattern '0x800700AA') { $refused++ } else { $other++; Get-Content "runs/$wait-$round-b.log" -Tail 5 }
    } else { $null = $b.CloseMainWindow(); $b.WaitForExit() }
    $clock.Restart()
    while ((Browsers) -gt 0 -and $clock.ElapsedMilliseconds -lt 30000) { Start-Sleep -Milliseconds 20 }
    $leaves += $clock.ElapsedMilliseconds
  }
  $slow = ($script:shows | Measure-Object -Maximum -Minimum -Average)
  $script:shows = @()
  $worst = ($leaves | Measure-Object -Maximum).Maximum
  $end = ($ends | Measure-Object -Maximum).Maximum
  Write-Output "RESULT wait $wait ms: $refused of $Rounds starts refused with 0x800700AA, $other other failures. The app ended at most $end ms after the close. WebView2 was gone at most $worst ms after the app's end. The window and WebView2 ran $($slow.Minimum) to $($slow.Maximum) ms after the start, on average $([int]$slow.Average) ms"
}
