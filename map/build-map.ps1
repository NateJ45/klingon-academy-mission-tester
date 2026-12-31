# Has Ghidra read ka.exe from the TEST COPY, names what is known, and writes map\functions.tsv and map\ranges.tsv. Run setup.ps1 first.
#   powershell -ExecutionPolicy Bypass -File map\build-map.ps1 -Ghidra C:\Tools\ghidra\ghidra_12.2_PUBLIC -Projects C:\ghidra-projects
# The first run reads the whole program, which takes a minute or two. Later runs only do the naming.
# The Ghidra project holds game code, so keep it out of this repo and don't share it.
param(
    [Parameter(Mandatory)][string]$Ghidra,
    [Parameter(Mandatory)][string]$Projects
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
if (-not (Test-Path "$root\game-data\settings.json")) { throw 'run setup.ps1 first' }
$game = (Get-Content "$root\game-data\settings.json" -Raw | ConvertFrom-Json).game
$run = "$Ghidra\support\analyzeHeadless.bat"
if (-not (Test-Path $run)) { throw "cannot find $run" }
New-Item -ItemType Directory $Projects -Force | Out-Null
$Projects = (Resolve-Path $Projects).Path
if ("$Projects\".StartsWith("$root\", 'OrdinalIgnoreCase')) { throw 'keep the Ghidra project outside this repo' }
if ((Get-FileHash "$game\ka.exe" -Algorithm SHA256).Hash -notlike 'FC6C4966869C6781FDEB*') { throw 'this map is for ka.exe 1.0.2, and yours is a different file' }

$what = if (Test-Path "$Projects\klingon-academy.gpr") { '-process', 'ka.exe', '-noanalysis' } else { '-import', "$game\ka.exe" }
$log = "$Projects\map.log"
if (Test-Path $log) { Remove-Item $log }
& $run $Projects klingon-academy @what -scriptPath $PSScriptRoot -postScript NameEverything.java `
    "$PSScriptRoot\commands.tsv" "$PSScriptRoot\known.tsv" "$PSScriptRoot\functions.tsv" "$PSScriptRoot\ranges.tsv" -log $log | Out-Null
$result = Select-String -Path $log -Pattern 'MAP functions=.*' | Select-Object -Last 1
if (-not $result) { throw "Ghidra did not finish the naming. See $log" }
$result.Matches[0].Value
