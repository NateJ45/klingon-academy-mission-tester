# The live control window. Opened by play-debug.ps1, and closes itself when the game does.
# Buttons and typed commands are added to ka-live.txt, which the debug missions follow (see docs/live-control.md).
param(
    [Parameter(Mandatory)][string]$Log,
    [Parameter(Mandatory)][string]$Commands,
    [Parameter(Mandatory)][string]$Scenes,
    [string]$Mission = '',
    [string]$Picture = ''          # for checking the window itself: save a picture of it and close
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
[Windows.Forms.Application]::EnableVisualStyles()
$state = @{ at = 0L; rest = ''; mission = $Mission; system = ''; ships = @(); newShips = @(); values = [ordered]@{}; save = $false }

$form = New-Object Windows.Forms.Form -Property @{
    Text = 'Klingon Academy live control'; Size = '740,640'; MinimumSize = '560,480'; StartPosition = 'Manual'
    Font = [Drawing.Font]::new('Segoe UI', [single]9)
}
# next to the game rather than under it, when there is a second screen
$screen = [Windows.Forms.Screen]::AllScreens | Where-Object { -not $_.Primary } | Select-Object -First 1
if (-not $screen) { $screen = [Windows.Forms.Screen]::PrimaryScreen }
$form.Location = New-Object Drawing.Point ($screen.WorkingArea.X + 40), ($screen.WorkingArea.Y + 40)

function Send([string]$line) {
    # one whole line at a time, because the game may read the file at any moment
    foreach ($try in 1..20) {
        try { [IO.File]::AppendAllText($Commands, "$line`n"); break } catch { Start-Sleep -Milliseconds 20 }
    }
}
function Add-Button($panel, [string]$text, [scriptblock]$do) {
    $b = New-Object Windows.Forms.Button -Property @{ Text = $text; AutoSize = $true; Margin = '3,3,3,3' }
    $b.Add_Click($do)
    $panel.Controls.Add($b)
}
function New-Row { New-Object Windows.Forms.FlowLayoutPanel -Property @{ Dock = 'Fill'; AutoSize = $true; WrapContents = $true; Margin = '0,0,0,0' } }
function New-List([string[]]$columns, [int[]]$widths) {
    $l = New-Object Windows.Forms.ListView -Property @{ View = 'Details'; FullRowSelect = $true; HideSelection = $false; MultiSelect = $false; Dock = 'Fill' }
    for ($i = 0; $i -lt $columns.Count; $i++) { [void]$l.Columns.Add($columns[$i], $widths[$i]) }
    $l
}

$table = New-Object Windows.Forms.TableLayoutPanel -Property @{ Dock = 'Fill'; ColumnCount = 1; RowCount = 5; Padding = '8,8,8,8' }
$where = New-Object Windows.Forms.Label -Property @{ AutoSize = $true; Text = 'Waiting for a mission ...'; Margin = '3,3,3,6'; Font = [Drawing.Font]::new('Segoe UI', [single]11, [Drawing.FontStyle]::Bold) }

$jump = New-Row
$places = New-Object Windows.Forms.ComboBox -Property @{ Width = 220 }
$jump.Controls.Add($places)
Add-Button $jump 'Jump there' { if ($places.Text) { Send "jump $($places.Text)" } }
Add-Button $jump 'Warp there' { if ($places.Text) { Send "warp $($places.Text)" } }
Add-Button $jump 'Save this spot' { $state.save = $true; Send 'values' }
Add-Button $jump 'Load a spot ...' {
    $d = New-Object Windows.Forms.OpenFileDialog -Property @{ InitialDirectory = $Scenes; Filter = 'Saved spots (*.live)|*.live' }
    if ($d.ShowDialog($form) -eq 'OK') { foreach ($l in Get-Content $d.FileName) { if ($l.Trim() -and $l -notmatch '^\s*#') { Send $l } } }
}

$ship = New-Row
Add-Button $ship 'Fly to it' { if ($ships.SelectedItems.Count) { Send "near $($ships.SelectedItems[0].Text)" } }
Add-Button $ship 'Hail' { if ($ships.SelectedItems.Count) { Send "hail $($ships.SelectedItems[0].Text)" } }
Add-Button $ship 'Destroy' { if ($ships.SelectedItems.Count) { Send "destroy $($ships.SelectedItems[0].Text)" } }
Add-Button $ship 'Capture' { if ($ships.SelectedItems.Count) { Send "capture $($ships.SelectedItems[0].Text)" } }
Add-Button $ship 'Wreck' { if ($ships.SelectedItems.Count) { Send "wreck $($ships.SelectedItems[0].Text)" } }
Add-Button $ship 'Destroy all enemies' { Send 'destroy enemies' }
Add-Button $ship 'Safe on' { Send 'safe on' }
Add-Button $ship 'Safe off' { Send 'safe off' }
Add-Button $ship 'Speed 1' { Send 'speed 1' }
Add-Button $ship 'Speed 4' { Send 'speed 4' }

$tabs = New-Object Windows.Forms.TabControl -Property @{ Dock = 'Fill' }
$ships = New-List 'Ship here', 'Side', 'Hull' 330, 100, 80
$objectives = New-List 'Objective', 'State' 400, 140
$values = New-List 'Value', 'Now', 'Before' 320, 130, 130
foreach ($t in @(@('Ships', $ships), @('Objectives', $objectives), @('Mission values', $values))) {
    $page = New-Object Windows.Forms.TabPage $t[0]; $page.Controls.Add($t[1]); $tabs.TabPages.Add($page)
}
$tabs.Add_SelectedIndexChanged({ if ($tabs.SelectedIndex -eq 2) { Send 'values' } })
# double-click a value to change it: this only fills in the command, so nothing happens by accident
$values.Add_DoubleClick({ if ($values.SelectedItems.Count) { $i = $values.SelectedItems[0]; $typed.Text = "set $($i.Text) $($i.SubItems[1].Text)"; [void]$typed.Focus() } })
$objectives.Add_DoubleClick({ if ($objectives.SelectedItems.Count) { $typed.Text = "objective 2 $($objectives.SelectedItems[0].Text)"; [void]$typed.Focus() } })

$bottom = New-Object Windows.Forms.TableLayoutPanel -Property @{ Dock = 'Fill'; AutoSize = $true; ColumnCount = 2; RowCount = 2; Margin = '0,0,0,0' }
[void]$bottom.ColumnStyles.Add((New-Object Windows.Forms.ColumnStyle 'Percent', 100))
[void]$bottom.ColumnStyles.Add((New-Object Windows.Forms.ColumnStyle 'AutoSize'))
$typed = New-Object Windows.Forms.TextBox -Property @{ Dock = 'Fill'; Margin = '3,6,3,3' }
$send = New-Object Windows.Forms.Button -Property @{ Text = 'Send command'; AutoSize = $true }
$send.Add_Click({ if ($typed.Text.Trim()) { Send $typed.Text.Trim(); $typed.Text = '' } })
$form.AcceptButton = $send
$answer = New-Object Windows.Forms.Label -Property @{ AutoSize = $true; Text = ' '; Margin = '3,3,3,3' }
$bottom.Controls.Add($typed, 0, 0); $bottom.Controls.Add($send, 1, 0); $bottom.Controls.Add($answer, 0, 1)

foreach ($s in 'AutoSize', 'AutoSize', 'AutoSize', 'Percent', 'AutoSize') { [void]$table.RowStyles.Add((New-Object Windows.Forms.RowStyle $s, 100)) }
$i = 0; foreach ($c in $where, $jump, $ship, $tabs, $bottom) { $table.Controls.Add($c, 0, $i++) }
$form.Controls.Add($table)

$names = @{ '0' = 'not decided'; '1' = 'passed'; '2' = 'passed'; '3' = 'partly passed'; '4' = 'partly failed' }
$sides = @{ '0' = 'friend'; '1' = 'neutral'; '2' = 'enemy' }

# Sets one row by its first column. Rows are kept in place, so a selection survives.
function Set-Row($list, [string]$name, [string[]]$cells) {
    $row = $list.Items | Where-Object { $_.Text -eq $name } | Select-Object -First 1
    if (-not $row) { $row = $list.Items.Add($name); foreach ($c in $cells) { [void]$row.SubItems.Add($c) }; return }
    for ($n = 0; $n -lt $cells.Count; $n++) { if ($row.SubItems[$n + 1].Text -ne $cells[$n]) { $row.SubItems[$n + 1].Text = $cells[$n] } }
}
function Save-Spot {
    $folder = Join-Path $Scenes $(if ($state.mission) { $state.mission } else { 'other' })
    New-Item -ItemType Directory $folder -Force | Out-Null
    $file = Join-Path $folder "$($state.system -replace '[^\w ]', '' -replace ' +', '-') $(Get-Date -Format 'yyyy-MM-dd HHmmss').live"
    # Handles are only good for the game that made them. And a new game has to load each system's ships itself,
    # so what says that a system has been visited or loaded stays out too.
    $lines = @($state.values.GetEnumerator() | Where-Object { $_.Key -cnotmatch '^h[A-Z]' -and $_.Key -notmatch 'FirstTime|Visited|Loaded$|ShipsInit|TimeIn$' -and $_.Value -ne '' } | ForEach-Object { "set $($_.Key) $($_.Value)" })
    [IO.File]::WriteAllLines($file, @("# $($state.mission) in $($state.system), saved $(Get-Date -Format 'yyyy-MM-dd HH:mm')") + $lines + "jump $($state.system)")
    $answer.Text = "Saved to $file"
}
function Read-Line([string]$line) {
    if ($line -notmatch '^\d+ \S+ (?:SCRIPT DEBUG: )?(.*)$') { return }
    $text = $Matches[1]
    if ($text -match '^LIVE (.*)$') {
        $live = $Matches[1]
        switch -Regex -CaseSensitive ($live) {
            '^playing (.*)$' {
                # another mission, or the same one again: nothing on show is true any more
                $state.mission = $Matches[1]; $state.values.Clear(); $state.newShips = @(); $state.save = $false
                $places.Items.Clear(); $ships.Items.Clear(); $objectives.Items.Clear(); $values.Items.Clear()
                break
            }
            '^system (.*)$' { $state.system = $Matches[1]; $state.newShips = @(); $where.Text = "$($state.mission.ToUpper())  $($Matches[1])".Trim(); break }
            '^systems (.*)$' {
                foreach ($m in [regex]::Matches($Matches[1], '\d+\|#(.*?)#(?=\d+\||$)')) { [void]$places.Items.Add($m.Groups[1].Value) }
                break
            }
            '^ship (\d+) (-?\d+) (\S+) (.*)$' { $state.newShips += , @($Matches[4], $(if ($sides[$Matches[2]]) { $sides[$Matches[2]] } else { 'unknown' }), $Matches[3]); break }
            '^ships done' {
                $here = @($state.newShips | ForEach-Object { $_[0] })
                foreach ($gone in @($ships.Items | Where-Object { $_.Text -notin $here })) { $ships.Items.Remove($gone) }
                foreach ($s in $state.newShips) { Set-Row $ships $s[0] $s[1], $s[2] }
                break
            }
            '^value (\w+)=(.*)$' {
                $n = $Matches[1]; $v = $Matches[2]; $old = $state.values[$n]
                if ($null -eq $old) { Set-Row $values $n $v, '' } elseif ($old -ne $v) { Set-Row $values $n $v, $old }
                $state.values[$n] = $v
                break
            }
            '^values done' { if ($state.save) { $state.save = $false; Save-Spot }; break }
            default { $answer.Text = $live; $answer.ForeColor = if ($live -match '^FAILED') { 'Firebrick' } else { 'Black' } }
        }
    }
    elseif ($text -match '^OBJECTIVE (?!TEXT)(.+)=(-?\d+)$') { $s = $names[$Matches[2]]; Set-Row $objectives $Matches[1] $(if ($s) { $s } else { 'failed' }) }
    elseif ($text -match '^OBJECTIVE TEXT ([^=]+)=') { Set-Row $objectives $Matches[1] 'not decided' }
}
function Read-Log {
    if (Test-Path $Log) {
        $file = [IO.File]::Open($Log, 'Open', 'Read', 'ReadWrite, Delete')
        try {
            [void]$file.Seek($state.at, 'Begin')
            $bytes = New-Object byte[] ([Math]::Min($file.Length - $state.at, 2MB))
            $got = $file.Read($bytes, 0, $bytes.Length); $state.at += $got
        } finally { $file.Dispose() }
        $lines = ($state.rest + [Text.Encoding]::UTF8.GetString($bytes, 0, $got)) -split "`n"
        $state.rest = $lines[-1]
        # most lines are not for this window, so pick the few that are first
        if ($lines.Count -gt 1) { foreach ($l in $lines[0..($lines.Count - 2)] -match 'LIVE |OBJECTIVE ') { Read-Line $l.TrimEnd("`r") } }
    }
}
$timer = New-Object Windows.Forms.Timer -Property @{ Interval = 300 }
$timer.Add_Tick({
    $timer.Stop()
    Read-Log
    if ($Picture) {
        $b = New-Object Drawing.Bitmap $form.Width, $form.Height
        $form.DrawToBitmap($b, (New-Object Drawing.Rectangle 0, 0, $form.Width, $form.Height)); $b.Save($Picture); $form.Close(); return
    }
    if (Test-Path "$(Split-Path $Log)\finished") { $form.Close(); return }
    $timer.Start()
})
$timer.Start()
[void]$form.ShowDialog()
