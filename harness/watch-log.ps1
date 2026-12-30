# Shows the game log live. Opened by play-debug.ps1, and closes itself when the game does.
param([Parameter(Mandatory)][string]$Log)
$Host.UI.RawUI.WindowTitle = 'Klingon Academy log'
$done = "$(Split-Path $Log)\finished"
while (-not (Test-Path $Log)) { if (Test-Path $done) { exit }; Start-Sleep -Milliseconds 200 }
$file = [IO.File]::Open($Log, 'Open', 'Read', 'ReadWrite, Delete')
$reader = New-Object IO.StreamReader $file
$first = $null
while ($true) {
    $line = $reader.ReadLine()
    if ($null -eq $line) { if (Test-Path $done) { exit }; Start-Sleep -Milliseconds 100; continue }
    $part = $line -split ' ', 3
    if ($part.Count -lt 3 -or $part[0] -notmatch '^\d+$' -or -not $part[2].Trim()) { continue }
    if ($part[2] -match 'LIVE (system|systems|ship|ships|value|values) ') { continue }   # those are for the live control window
    if ($null -eq $first) { $first = [long]$part[0] }
    $color = if ($part[2] -match 'BUG MARK|OBJECTIVE') { 'Yellow' }
             elseif ($part[2] -match '^SCRIPT DEBUG') { 'Green' }
             elseif ($part[2] -match '^(developer menu|frame rate)') { 'Cyan' }
             else { 'DarkGray' }
    Write-Host ('{0,7:N1}  {1}' -f (([long]$part[0] - $first) / 1000), $part[2]) -ForegroundColor $color
}
