# desktop-widget 프로세스와 모든 하위 프로세스(WebView2 msedgewebview2.exe 포함)의
# 메모리(WorkingSet64) 합계를 MB로 출력한다. 목표: Private 합계 200MB 이하 (NFR-1).
# 사용법: powershell -ExecutionPolicy Bypass -File scripts\measure-memory.ps1

$all = Get-CimInstance Win32_Process
$roots = $all | Where-Object { $_.Name -eq 'desktop-widget.exe' }
if (-not $roots) {
    Write-Output "desktop-widget이 실행 중이 아닙니다"
    exit 1
}

# ParentProcessId를 따라 하위 프로세스를 재귀로 모은다.
$ids = New-Object System.Collections.Generic.List[int]
$queue = New-Object System.Collections.Generic.Queue[int]
foreach ($r in $roots) { $queue.Enqueue([int]$r.ProcessId) }
while ($queue.Count -gt 0) {
    $id = $queue.Dequeue()
    if ($ids.Contains($id)) { continue }
    $ids.Add($id)
    foreach ($c in ($all | Where-Object { $_.ParentProcessId -eq $id })) {
        $queue.Enqueue([int]$c.ProcessId)
    }
}

$rows = foreach ($id in $ids) {
    $p = Get-Process -Id $id -ErrorAction SilentlyContinue
    if ($p) {
        [pscustomobject]@{
            Name      = $p.ProcessName
            PID       = $p.Id
            WorkingMB = [math]::Round($p.WorkingSet64 / 1MB, 1)
            PrivateMB = [math]::Round($p.PrivateMemorySize64 / 1MB, 1)
        }
    }
}

$rows | Sort-Object WorkingMB -Descending | Format-Table -AutoSize | Out-String | Write-Output
$totalWs = [math]::Round(($rows | Measure-Object WorkingMB -Sum).Sum, 1)
$totalPriv = [math]::Round(($rows | Measure-Object PrivateMB -Sum).Sum, 1)
Write-Output ("프로세스 {0}개 / 합계 WorkingSet {1} MB / 합계 Private {2} MB / 목표 Private 200 MB" -f $rows.Count, $totalWs, $totalPriv)
