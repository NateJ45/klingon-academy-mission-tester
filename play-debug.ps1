# Play the TEST COPY yourself, with the developer tools on. Run setup.ps1 first.
#   powershell -ExecutionPolicy Bypass -File play-debug.ps1                 the normal menus
#   powershell -ExecutionPolicy Bypass -File play-debug.ps1 -Mission k16    straight into one mission
# In the game:  Ctrl+F10 developer menu   Ctrl+F11 frame rate   Ctrl+F12 mark a bug (picture and log)
#   add -Rebuild after you change the mission source
#   add -Spot <file> to start from a saved spot (see docs/live-control.md)
param([string]$Mission = '', [string]$Spot = '', [switch]$Rebuild)
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
if (-not (Test-Path "$root\game-data\settings.json")) { throw 'run setup.ps1 first' }
$settings = Get-Content "$root\game-data\settings.json" -Raw | ConvertFrom-Json
$game = $settings.game
if (-not (Test-Path "$game\KA-TEST-COPY.txt")) { throw "$game is not marked as a test copy" }
if (Get-Process ka -ErrorAction SilentlyContinue) { throw 'Klingon Academy is already running. Close it first' }
$debug = "$root\game-data\debug"
if ($Spot) {
    if (-not $Mission) { throw 'a saved spot needs -Mission too' }
    $Spot = (Resolve-Path $Spot).Path
}
# build again when the live control or the hook is newer than the missions
$built = Get-Item "$debug\K01X.INT" -ErrorAction SilentlyContinue
$changed = Get-Item "$root\harness\live.js", "$root\harness\hook.js", "$root\harness\build-debug.js" | Where-Object { $built -and $_.LastWriteTime -gt $built.LastWriteTime }
if ($Rebuild -or -not $built -or $changed) {
    'Building the debug missions ...'
    node "$root\harness\build-debug.js" $settings.scripts $debug
}

Copy-Item "$root\target\i686-pc-windows-msvc\release\dinput.dll" "$game\dinput.dll" -Force
# Mission 9 keeps the community fix that comes as a loose file with some copies of the game.
Get-ChildItem "$debug\*.INT" | Where-Object { $_.Name -ne 'K09X.INT' -or -not (Test-Path "$game\SCRIPTS\K09X.INT") } |
    Copy-Item -Destination "$game\SCRIPTS" -Force
if (Test-Path "$game\SCRIPTS\MAIN.INT") { Remove-Item "$game\SCRIPTS\MAIN.INT" -Force }
if ($Mission) {
    if (-not (Test-Path "$game\SCRIPTS\$($Mission.ToUpper())X.INT") -and $Mission -ne 'k12') { throw "there is no mission $Mission" }
    node "$root\harness\start-in-mission.js" "$root\game-data\main.int" "$($Mission.ToLower())x.int" "$game\SCRIPTS\MAIN.INT" | Out-Null
    if ($LASTEXITCODE) { throw 'could not patch the menu script' }
}

# what the live control window sends, and what the missions follow
$commands = "$game\ka-live.txt"
$first = @(if ($Spot) { "only $($Mission.ToLower())"; Get-Content $Spot | Where-Object { $_.Trim() -and $_ -notmatch '^\s*#' } }) + '# live control'
[IO.File]::WriteAllText($commands, ($first -join "`n") + "`n")

$out = "$root\target\play\$(Get-Date -Format 'yyyy-MM-dd-HHmmss')"
New-Item -ItemType Directory $out -Force | Out-Null
$env:KA_PLAY = '1'; $env:KA_TEST_INPUT = $null
$env:KA_TEST_DEBUG = "$out\game.log"; $env:KA_TEST_CRASH = "$out\crash.txt"; $env:KA_TEST_LOG = "$out\dinput.log"
$start = Get-Date
# 4 = show the log window without making it the front window, because the game must be in front to get the mouse
$watch = "powershell -NoProfile -ExecutionPolicy Bypass -File `"$root\harness\watch-log.ps1`" -Log `"$out\game.log`""
$shell = New-Object -ComObject WScript.Shell
[void]$shell.Run($watch, 4, $false)
$control = "powershell -NoProfile -ExecutionPolicy Bypass -File `"$root\harness\control.ps1`" -Log `"$out\game.log`" -Commands `"$commands`" -Scenes `"$root\game-data\spots`" -Mission `"$Mission`""
[void]$shell.Run($control, 4, $false)
try {
    $p = Start-Process "$game\ka.exe" -WorkingDirectory $game -PassThru
    'Playing. Ctrl+F10 developer menu, Ctrl+F11 frame rate, Ctrl+F12 mark a bug. Alt+Tab for the live control window.'
    $p.WaitForExit()
} finally {
    $env:KA_PLAY = $null
    New-Item -ItemType File "$out\finished" -Force | Out-Null   # tells the log window to close
}

# Pictures the game took: give each bug mark the first one taken after it.
Add-Type -AssemblyName System.Drawing
$pictures = @(Get-ChildItem "$game\scrn*.bmp" | Where-Object LastWriteTime -gt $start | Sort-Object LastWriteTime)
if (Test-Path "$out\game.log") {
    $born = $null; $n = 0
    foreach ($m in Select-String -Path "$out\game.log" -Pattern '^\d+' ) {
        if ($null -eq $born) { $born = [long]$m.Matches[0].Value; $zero = (Get-Item "$out\game.log").CreationTime }
        if ($m.Line -notmatch 'BUG MARK (\d+)') { continue }
        $n = $Matches[1]; $at = $zero.AddMilliseconds([long]$m.Matches[0].Value - $born - 1000)
        $pic = $pictures | Where-Object { $_.LastWriteTime -gt $at -and $_.LastWriteTime -lt $at.AddSeconds(6) } | Select-Object -First 1
        if ($pic) { $b = [Drawing.Image]::FromFile($pic.FullName); $b.Save("$out\bug-$n.png", [Drawing.Imaging.ImageFormat]::Png); $b.Dispose() }
    }
    Push-Location $root
    try { cargo run -q -- bugs $out } finally { Pop-Location }
}
"Everything from this session: $out"
