# Plays one mission test in the TEST COPY of the game and says how it ended. Run setup.ps1 first.
#   powershell -ExecutionPolicy Bypass -File harness\test-mission.ps1 -Mission k04 -Test played-properly
# Add -Fixed to test the mission with the fixes from the fixes folder.
# Exit code: 0 the mission ended (passed or failed), 1 it stalled or crashed, 3 the run stopped early or could not start.
param(
    [Parameter(Mandatory)][string]$Mission,
    [Parameter(Mandatory)][string]$Test,
    [switch]$Fixed,
    [int]$Speed = 1,
    [int]$Uptime = 0,                  # pretends Windows has been on for this many hours longer
    [int]$Wrap = 0,                    # makes the script engine's clock go back to zero this many seconds after the game starts
    [int]$Fps = 0,                     # holds the game to this many frames per second once the movies are over; 0 is no limit
    [int]$Seconds = 420
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
if (-not (Test-Path "$root\game-data\settings.json")) { throw 'run setup.ps1 first' }
$settings = Get-Content "$root\game-data\settings.json" -Raw | ConvertFrom-Json
$game = $settings.game
# a test is a .live file with one simple command per line, or a .txt file in the game's script language
$steps = "$PSScriptRoot\missions\$Mission\$Test.live"
$live = Test-Path $steps
if (-not $live) { $steps = "$PSScriptRoot\missions\$Mission\$Test.txt" }
if (-not (Test-Path $steps)) { throw "there is no test $Test for $Mission" }
if (-not (Test-Path "$game\KA-TEST-COPY.txt")) { throw "$game is not marked as a test copy" }
$out = "$root\target\runs\$Mission-$Test" + $(if ($Fixed) { '-fixed' })
$fixes = @(if ($Fixed -or $Mission -eq 'k12') { "-fixes=$Mission" })   # mission 12 doesn't compile without its fix
$build = "$out\build"
if (Test-Path $out) { Remove-Item $out -Recurse -Force }
New-Item -ItemType Directory $build | Out-Null

node "$root\tools\preprocess.js" "$($settings.scripts)\$Mission\$Mission.ssl" "$build\plain.ssw" -D__DEBUG @fixes
if ($LASTEXITCODE) { throw 'could not read the mission source' }
node "$PSScriptRoot\add-driver.js" "$build\plain.ssw" $steps "$build\${Mission}x.ssw"
if ($LASTEXITCODE) { throw 'could not add the test to the mission' }
Push-Location $build
# through cmd, because Windows PowerShell treats the compiler's normal progress line as an error
try { cmd /c "`"$($settings.scripts)\compile.exe`" ${Mission}x.ssw > compile.txt 2>&1" } finally { Pop-Location }
if (-not (Test-Path "$build\${Mission}x.int")) { Get-Content "$build\compile.txt" -Tail 3; throw 'the mission did not compile' }
node "$PSScriptRoot\start-in-mission.js" "$root\game-data\main.int" "${Mission}x.int" "$build\main.int" | Out-Null
if ($LASTEXITCODE) { throw 'could not patch the menu script' }

Copy-Item "$root\target\i686-pc-windows-msvc\release\dinput.dll" "$game\dinput.dll" -Force
Copy-Item "$build\${Mission}x.int" "$game\SCRIPTS\$($Mission.ToUpper())X.INT" -Force
Copy-Item "$build\main.int" "$game\SCRIPTS\MAIN.INT" -Force
if ($live) { [IO.File]::WriteAllText("$game\ka-live.txt", ((Get-Content $steps) -join "`n") + "`n") } elseif (Test-Path "$game\ka-live.txt") { Remove-Item "$game\ka-live.txt" -Force }
$env:KA_TEST_UPTIME = $Uptime
$env:KA_TEST_WRAP = $Wrap
& "$PSScriptRoot\run-game.ps1" -Game $game -Out $out -Input_ "$PSScriptRoot\skip-movies.txt" -Seconds $Seconds -Speed $Speed -Fps $Fps -InputUntil 'KATEST', 'LIVE' -Until 'KATEST DONE', 'LIVE DONE', 'Debrief menu' |
    Where-Object { $_ -notmatch '^  window' }
if (-not (Test-Path "$out\game.log")) { exit 3 }
if ($Speed -gt 1) { "note: at speed $Speed the voices lag behind the clock, so repeat this at normal speed before you trust it" }
$rates = @(Select-String -Path "$out\dinput.log" -Pattern 'FRAMES (\d+) per second, (\d+) to (\d+) ms' | ForEach-Object { [int]$_.Matches[0].Groups[1].Value } | Sort-Object)
if ($rates) { "frames per second: usually $($rates[[int][Math]::Floor($rates.Count / 2)]), lowest $($rates[0]), highest $($rates[-1])" }
'--- steps'
Select-String -Path "$out\game.log" -Pattern 'KATEST (warp|destroying|hailing|arrived|mission|DONE)|LIVE (does|ok|FAILED|made|destroying|arrived|DONE)|Mission Ends in' |
    ForEach-Object { $_.Line -replace '^\d+ \S+ (SCRIPT DEBUG: )?', '  ' }
if ($live) {
    $log = Get-Content "$out\game.log"
    if ($log -match 'LIVE FAILED') { 'the test failed'; exit 1 }
    if ($log -match 'LIVE DONE') { 'the test passed'; exit 0 }
    # the mission can end while an earlier step is still waiting, which is fine when an ending is what the test is about
    if (($log -match 'Debrief menu') -and ((Get-Content $steps) -match '^\s*ending\b')) { 'the test passed: the mission ended'; exit 0 }
    'the test failed: the game stopped before the last step'; exit 1
}
Push-Location $root
try { cargo run -q -- check $out; $code = $LASTEXITCODE } finally { Pop-Location }
exit $code
