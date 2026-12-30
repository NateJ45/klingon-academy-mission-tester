# Klingon Academy mission tester

Tests *Star Trek: Klingon Academy* missions in the real game with nobody playing, and turns a crash or a stuck mission into a readable bug report. It also has a debug mode for playing the game yourself, with the developers' own tools switched on, and [a map of the game's program](map/README.md) for tracing a problem to the code behind it.

Made for anyone fixing the original missions, and for [Klingon Academy: Refit](https://github.com/Refit-Shipyards/klingon-academy-refit). It's a fan project, not connected to Interplay or Paramount. There are no game files or mission scripts in here: you need your own copy of the game.

**Status:** early. Only mission 4 has tests so far.

## What it does

A test plays a mission by script: it warps the player's ship from system to system, destroys the enemies, hails ships and waits. Then it tells you whether the mission **ended**, **stalled** or **crashed**.

It checks mission logic: objectives, triggers, and whether the ending works. It doesn't test combat, difficulty or how anything looks.

## What you need

- Windows, and Klingon Academy with the 1.02 patch
- The official mission source, from [KlingonAcademy.com, Modding Tools](https://www.klingonacademy.com/downloads/showcat.php?id=11), unpacked
- [Node.js](https://nodejs.org)
- [Rust](https://rustup.rs), with the Visual Studio C++ build tools it asks for
- Free disk space for a second copy of the game

## Set up

```powershell
powershell -ExecutionPolicy Bypass -File setup.ps1 -Game "C:\Games\Klingon Academy" -Scripts "C:\ka-scripts\Scripts"
```

`-Scripts` is the folder that holds `compile.exe`, `KAlib` and `k01` to `k25`. Setup makes a separate test copy of the game in `C:\Games\ka-test` (change it with `-TestCopy`). Your real game is only read, never changed.

## Run a test

```powershell
powershell -ExecutionPolicy Bypass -File harness\test-mission.ps1 -Mission k04 -Test played-properly
```

A run takes about 3 to 5 minutes, and the game covers your main screen. It won't start if you used the PC in the last two minutes, and it closes the game if you touch the mouse or keyboard.

| Mission 4 test | What it does |
|---|---|
| `played-properly` | Plays the normal route. Ends with a pass. |
| `hail-fleet-early` | The same route, but hails Poktarl's fleet once before the distress call. Ends with a fail, which is a bug. |
| `ignore-distress-call` | Clears Bernard and skips Halsey. Never ends, which is a bug. |

The steps it prints show the objectives: 0 is not decided, 2 is passed, 4 and up is failed. The full game log is in `target\runs\<mission>-<test>\game.log`.

## Play with the developer tools on

```powershell
powershell -ExecutionPolicy Bypass -File play-debug.ps1 -Mission k16
```

This starts the test copy with your real mouse and keyboard, and shows the game's log live in a second window. Leave out `-Mission` to start at the normal menus. Click the game once if it isn't the window in front, because Windows won't give it the mouse until it is.

| Key | What it does |
|---|---|
| Ctrl+F10 | The developer menu Interplay left in the game: invulnerability, collisions, next ship, warp to the target, destroy the target, AI commands, graphics settings and more. |
| Ctrl+F11 | The frame rate. |
| Ctrl+F12 | Marks a bug. The game saves a picture, and you get a report when you quit. In the menus and movies there's a report but no picture. |

- While the developer menu is up, the keys it lists (`;`, A, S, D, F, G, H, J, K, L, `.`, Enter, `+`, `-`, `*` and `/`) belong to the menu. They go back to normal when you close it with Ctrl+F10.
- The first page lists Esc as "Exit sim", so expect it to leave the mission.
- Opening the menu and moving between its pages is tested. Most of the single commands haven't been tried yet.
- "Toggle debug" in the script menu does nothing. No other part of the game reads that setting.
- Every mission except 12 runs as a debug version, which logs its script steps and each change to an objective. If your game has a loose `SCRIPTS\K09X.INT`, mission 9 keeps that file and logs less.
- After you change the mission source, add `-Rebuild`.

Everything from a session goes in `target\play\<date and time>`: the log, and for each bug you marked a picture (`bug-1.png`) and a report (`bug-1.txt`) with the mission, the objectives and the last 150 log lines. If the game crashes, you get a report for that too.

## Make a bug report from a test

```powershell
cargo run -- report target\runs\k04-ignore-distress-call
```

This writes `report.txt` and prints a link to the Refit bug form with the short answers filled in. Nothing is ever sent for you. Windows user names are taken out of the report, but read it through before you share it.

## Add a test

Tests are text files in `harness/missions/<mission>/`, written in the game's own script language. Copy one of the mission 4 tests and change the steps.

- **Always write a test that plays the mission properly too.** If that one ends and yours doesn't, you know the mission stalled and not the test.
- Missions 1, 4, 6, 14 and 19 can take a test as they are. The others start differently, so `harness/add-driver.js` needs another place to attach.
- The debug version builds for every mission except 12, which stops on an undefined name.
- Mission 16 has reached live play by itself. Mission 5 waits at its opening briefing. The rest haven't been tried.
- The player's ship has no power in its warp drive at the start. Load power setting 7 before a warp, as the mission 4 tests do.

To try a script fix, change your copy of the mission source and run the same test again.

## How it works

| Part | What it does |
|---|---|
| `dinput-stub/` | A stand-in for the game's mouse and keyboard library, used only in the test copy. In a test it plays input from a file. In debug mode it passes your real input through and adds the three hotkeys. Either way it writes the game's debug log and records crashes. |
| `play-debug.ps1`, `harness/build-debug.js`, `harness/watch-log.ps1` | Debug mode: start the game, build the debug missions, show the log. |
| `harness/start-in-mission.js` | Changes the menu script so the game goes straight to one mission. |
| `harness/add-driver.js` | Adds the test steps to a mission's source before it's compiled. |
| `tools/` | Unpack a game file, preprocess mission source, list a compiled script, compare two scripts, find the number of every script command. |
| `map/` | What is known about the functions in `ka.exe`, and the script that has Ghidra name them. |
| `src/` | The `check`, `report` and `bugs` commands. |

The released `ka.exe` 1.0.2 still has over 2,000 calls to its debug log, but the two functions that print it were emptied out. The stand-in library points them at a working one, in memory only. If the program isn't the version it knows, it leaves it alone and you get no log.

The developer menu and the frame rate are each one number in the game's memory, which nothing in the released game switches on. The menu's 16 lines are normal game commands that shipped without keys, so debug mode gives them keys while the menu is up. The hotkeys only listen while the game is the window in front.

An antivirus program may not like a home-made `dinput.dll`. You build it yourself from the source here, so you can check what it does.

## Known limits

- Tried on one PC only, with Windows 11 and dgVoodoo.
- Pictures taken from outside the game come out black. The ones the game takes itself (Ctrl+F12, or Print Screen) are fine.
- One test at a time.

This was built with a lot of help from an AI tool (Claude), and checked by running it in the game.

## Licence

[MIT](LICENSE). It covers the code in this repository only, not the game or its scripts.
