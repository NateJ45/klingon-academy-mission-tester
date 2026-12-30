# Gets this PC ready to test missions. Safe to run again.
#   powershell -ExecutionPolicy Bypass -File setup.ps1 -Game "C:\Games\Klingon Academy" -Scripts "C:\ka-scripts\Scripts"
# -Game     your installed game. It is only read.
# -Scripts  the unpacked official mission source: the folder that holds compile.exe, KAlib and k01 to k25
# -TestCopy where the separate test copy goes (about the size of the game)
param(
    [Parameter(Mandatory)][string]$Game,
    [Parameter(Mandatory)][string]$Scripts,
    [string]$TestCopy = 'C:\Games\ka-test'
)
$ErrorActionPreference = 'Stop'
foreach ($tool in 'node', 'cargo', 'rustup') {
    if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) { throw "$tool is missing. See 'What you need' in README.md" }
}
foreach ($file in "$Game\ka.exe", "$Game\DATA.DAT", "$Scripts\compile.exe", "$Scripts\KAlib") {
    if (-not (Test-Path $file)) { throw "cannot find $file" }
}
$Game = (Resolve-Path $Game).Path.TrimEnd('\')
$Scripts = (Resolve-Path $Scripts).Path.TrimEnd('\')
$TestCopy = [IO.Path]::GetFullPath($TestCopy).TrimEnd('\')
if ("$TestCopy\".StartsWith("$Game\", 'OrdinalIgnoreCase')) { throw 'the test copy must be outside the real game folder' }

$mark = "$TestCopy\KA-TEST-COPY.txt"
if (Test-Path $mark) { "Using the test copy in $TestCopy" }
elseif (Test-Path $TestCopy) { throw "$TestCopy exists but is not a finished test copy. Move it away, or pick another -TestCopy" }
else {
    "Copying the game to $TestCopy ..."
    robocopy $Game $TestCopy /E /NFL /NDL /NJH /NP | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "copying failed (robocopy code $LASTEXITCODE)" }
    'Test copy made by klingon-academy-mission-tester. Not your normal game: tests and debug mode change files in here.' | Set-Content $mark
}

New-Item -ItemType Directory "$PSScriptRoot\game-data" -Force | Out-Null
node "$PSScriptRoot\tools\unpack.js" $Game DATA.DAT MAIN.INT "$PSScriptRoot\game-data\main.int"
if ($LASTEXITCODE -or -not (Test-Path "$PSScriptRoot\game-data\main.int")) { throw 'could not unpack the menu script' }
# the values the menu shares with every mission, for playing missions without the game
foreach ($file in 'GAME.TXT', 'CAMPAIGN.TXT') {
    node "$PSScriptRoot\tools\unpack.js" $Game DATA.DAT $file "$PSScriptRoot\game-data\$($file.ToLower())"
    if ($LASTEXITCODE) { throw "could not unpack $file" }
}
@{ game = $TestCopy; scripts = $Scripts } | ConvertTo-Json | Set-Content "$PSScriptRoot\game-data\settings.json"

# through cmd, because Windows PowerShell treats normal progress lines as errors
Push-Location $PSScriptRoot
try {
    cmd /c 'rustup target add i686-pc-windows-msvc 2>&1'
    if ($LASTEXITCODE) { throw 'could not add the 32-bit Rust target' }
    cmd /c 'cargo build -q -p dinput-stub --release --target i686-pc-windows-msvc 2>&1'
    if ($LASTEXITCODE) { throw 'could not build the stand-in input library' }
} finally { Pop-Location }
"Ready. Try: powershell -ExecutionPolicy Bypass -File harness\test-mission.ps1 -Mission k04 -Test played-properly"
"To play it yourself with the developer tools on: powershell -ExecutionPolicy Bypass -File play-debug.ps1"
