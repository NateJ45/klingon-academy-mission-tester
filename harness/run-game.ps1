# Starts the TEST COPY of the game with the stand-in input library and the debug log on,
# plays an input script, takes pictures of the game window, then closes the game it started.
# Never point -Game at the real install.
param(
    [string]$Game = 'C:\Games\ka-test',
    [Parameter(Mandatory)][string]$Out,
    [string]$Input_ = '',          # file with lines like "tap 0x1c", or "wait 2" (seconds), or "shot name"
    [int]$Seconds = 25,
    [string]$GameArgs = '-s',        # sound off
    [string[]]$InputUntil = @(),       # stop sending input once one of these texts shows up in the game log
    [string[]]$Until = @(),            # stop early once one of these texts shows up in the game log
    [int]$Speed = 1,                   # how many times faster than normal the game's clock runs (1 to 16)
    [int]$Fps = 0,                     # holds the game to this many frames per second once the input script is done; 0 is no limit
    [int]$IdleSeconds = 120            # refuse to start if the PC was used more recently than this
)
$ErrorActionPreference = 'Stop'
if (-not (Test-Path "$Game\KA-TEST-COPY.txt")) { throw "$Game is not marked as a test copy" }
New-Item -ItemType Directory $Out -Force | Out-Null
$log = "$Out\dinput.log"; $feed = "$Out\input.txt"
Remove-Item $log, $feed -ErrorAction SilentlyContinue
New-Item -ItemType File $feed | Out-Null
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public class KaWin {
 public delegate bool E(IntPtr h, IntPtr l); public struct R { public int L,T,Rt,B; }
 [DllImport("user32.dll")] static extern bool EnumWindows(E e, IntPtr l);
 [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr p, E e, IntPtr l);
 [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
 [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
 [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
 public struct LI { public uint c; public uint t; } [DllImport("user32.dll")] static extern bool GetLastInputInfo(ref LI l); [DllImport("kernel32.dll")] static extern uint GetTickCount();
 public static uint Idle(){ LI l=new LI(); l.c=8; GetLastInputInfo(ref l); return (GetTickCount()-l.t)/1000; }
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 static string T(IntPtr h){ var a=new StringBuilder(400); GetWindowText(h,a,400); return a.ToString().Trim(); }
 public static List<string> Info(uint pid, List<IntPtr> hs){ var o=new List<string>(); EnumWindows((h,l)=>{ uint p; GetWindowThreadProcessId(h,out p); if(p==pid && IsWindowVisible(h)){ var c=new StringBuilder(100); GetClassName(h,c,100); R r; GetWindowRect(h,out r); hs.Add(h); string kids=""; if(c.ToString()=="#32770") EnumChildWindows(h,(k,m)=>{ kids+=" | "+T(k); return true; },IntPtr.Zero); o.Add("["+c+"] '"+T(h)+"' "+r.L+","+r.T+" "+(r.Rt-r.L)+"x"+(r.B-r.T)+kids); } return true; },IntPtr.Zero); return o; }
}
"@
function Save-Shot([string]$name) {
    $hs = New-Object 'System.Collections.Generic.List[IntPtr]'
    [KaWin]::Info($p.Id, $hs) | ForEach-Object { "  window $_" }
    $i = 0
    foreach ($h in $hs) {
        $r = New-Object KaWin+R; [void][KaWin]::GetWindowRect($h, [ref]$r)
        $w = $r.Rt - $r.L; $t = $r.B - $r.T
        if ($w -lt 200 -or $t -lt 100) { continue }
        $b = New-Object Drawing.Bitmap $w, $t; $g = [Drawing.Graphics]::FromImage($b); $dc = $g.GetHdc()
        [void][KaWin]::PrintWindow($h, $dc, 2); $g.ReleaseHdc($dc); $i++
        # A 3D window prints black. Copy the screen instead, but only when the game is in front.
        if ([KaWin]::GetForegroundWindow() -eq $h) { $g.CopyFromScreen($r.L, $r.T, 0, 0, $b.Size) }
        $b.Save("$Out\$name-$i.png"); $g.Dispose(); $b.Dispose(); "  saved $name-$i.png ${w}x$t"
    }
}
# The game covers the main screen, so never start it while someone is using the PC.
$idle = [KaWin]::Idle()
if ($idle -lt $IdleSeconds) { "PC in use (last input $idle s ago), not starting"; exit 3 }
$env:KA_TEST_DEBUG = "$Out\game.log"; Remove-Item $env:KA_TEST_DEBUG -ErrorAction SilentlyContinue
$env:KA_TEST_CRASH = "$Out\crash.txt"; Remove-Item $env:KA_TEST_CRASH -ErrorAction SilentlyContinue
$env:KA_TEST_SPEED = $Speed; $env:KA_TEST_LOG = $log; $env:KA_TEST_INPUT = $feed
$start = Get-Date
$p = Start-Process "$Game\ka.exe" -ArgumentList $GameArgs -WorkingDirectory $Game -PassThru
"pid $($p.Id)"
try {
    if ($Input_) {
        foreach ($line in Get-Content $Input_) {
            $p.Refresh(); if ($p.HasExited) { break }
            if ($InputUntil -and (Test-Path $env:KA_TEST_DEBUG) -and (Select-String -Path $env:KA_TEST_DEBUG -SimpleMatch $InputUntil -List)) { break }
            if ($line -match '^\s*(#|$)') { continue }
            if ($line -match '^wait\s+([\d.]+)') { Start-Sleep -Milliseconds ([double]$Matches[1] * 1000) }
            elseif ($line -match '^shot\s+(\S+)') { "$([int]((Get-Date)-$start).TotalSeconds)s $line"; Save-Shot $Matches[1] }
            else { [IO.File]::AppendAllText($feed, "$line`n") }
        }
    }
    # Not from the start: at a low frame rate the game misses the key presses that skip its movies.
    if ($Fps) { [IO.File]::AppendAllText($feed, "fps $Fps`n") }
    while (((Get-Date) - $start).TotalSeconds -lt $Seconds) {
        $p.Refresh(); if ($p.HasExited) { break }
        # Our input never reaches Windows, so any new input here is a person who wants the PC back.
        if ([KaWin]::Idle() -lt 3) { 'someone is using the PC, stopping'; break }
        if ($Until -and (Test-Path $env:KA_TEST_DEBUG)) {
            $seen = Select-String -Path $env:KA_TEST_DEBUG -SimpleMatch $Until -List
            if ($seen) { "saw '$($seen.Pattern)'"; break }
        }
        Start-Sleep -Milliseconds 1000
    }
    $p.Refresh()
    if ($p.HasExited) { "game exited by itself, code $($p.ExitCode)" } else { "end: cpu {0:N1}s mem {1:N0}MB" -f $p.CPU, ($p.WorkingSet64 / 1MB); Save-Shot 'end' }
} finally {
    if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force -Confirm:$false; "closed the game" }
}
"files written in the test copy:"
Get-ChildItem $Game -Recurse -File | Where-Object LastWriteTime -gt $start | ForEach-Object { "  $($_.Length) $($_.FullName.Substring($Game.Length + 1))" }
