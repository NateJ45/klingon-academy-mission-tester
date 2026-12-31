# Klingon Academy mission tester

Finds and fixes bugs in the missions of *Star Trek: Klingon Academy*:

- **[Plays a mission without the game](docs/without-the-game.md)**, thousands of times in a few seconds, to find ways it can get stuck.
- **Tests a mission in the real game** with nobody playing, and turns a crash or a stuck mission into a readable bug report.
- **[Steers a mission while it runs](docs/live-control.md)**: jump to any system, destroy or capture a ship, change a value, save the spot.
- **Debug mode** for playing it yourself, with the developers' own tools switched on.
- **[Fixes](#the-fixes)** for the bugs it found, and [a map of the game's program](map/README.md) for tracing a problem to the code behind it.

Made for anyone fixing the original missions, and for [Klingon Academy: Refit](https://github.com/Refit-Shipyards/klingon-academy-refit). It's a fan project, not connected to Interplay or Paramount. There are no game files or mission scripts in here: you need your own copy of the game.

**Status:** early, but all 25 campaign missions build and can be steered. Missions 4, 6, 14 and 22 have tests.

## What it does

A test in the real game plays a mission by script: it warps the player's ship from system to system, destroys the enemies, hails ships and waits. Then it tells you whether the mission **ended**, **stalled** or **crashed**.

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

The game covers your main screen. It won't start if you used the PC in the last two minutes, and it closes the game if you touch the mouse or keyboard.

- Add `-Speed 4` to run the game's clock four times as fast. A short test then takes about half a minute. **Voices still play at their normal speed,** so in a mission where a timer runs during a conversation, a fast run can turn out differently. Mission 4's normal route fails at speed 4 for that reason. Use it for a quick look, and repeat at normal speed before you call something a bug or a fix.
- Add `-Fps 30` to hold the game to 30 frames per second, to check whether something depends on the frame rate. More in [docs/live-control.md](docs/live-control.md).
- Add `-Fixed` to run the test with our fixes in the mission.

| Test | What it checks | Original | Fixed |
|---|---|---|---|
| `k04 played-properly` | The normal route | passes | passes |
| `k04 hail-fleet-early` | Hailing Poktarl's fleet once before the distress call too | mission fails | passes |
| `k04 ignore-distress-call` | Clearing Bernard and skipping Halsey | never ends | mission fails, as it should |
| `k06 resten-first` | Going to Resten before anywhere else | stuck there for good | can leave |
| `k06 engage-on-battle-power` | Pressing Engage with battle power on, after a fight | the ship stays where it is | no fix yet |
| `k06 back-to-petras` | Leaving Petras for Janus right after the fight | passes | not needed |
| `k06 cargo-arrives` | The whole route, until the cargo ship arrives | usually passes, your fleet has to win a battle first | not needed |
| `k06 fleet-attacks-station` | Your fleet destroying the station without your help | usually passes, the battle has luck in it | not needed |
| `k06 petras-first` | The normal order, to compare it with | can leave | not needed |
| `k14 korrok-left-early` | Leaving the enemies at Korrok behind | never ends | mission fails, as it should |
| `k22 last-ship-captured` | Capturing Melkor's last ship | doesn't count | counts |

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
- Every mission runs as a debug version, which logs its script steps and each change to an objective. If your game has a loose `SCRIPTS\K09X.INT`, mission 9 keeps that file and logs less.
- A small window opens too, for [live control](docs/live-control.md): jump to a system, destroy or capture a ship, change the mission's values, or save the spot and start from it later.
- After you change the mission source, add `-Rebuild`.

Everything from a session goes in `target\play\<date and time>`: the log, and for each bug you marked a picture (`bug-1.png`) and a report (`bug-1.txt`) with the mission, the objectives and the last 150 log lines. If the game crashes, you get a report for that too.

## Make a bug report from a test

```powershell
cargo run -- report target\runs\k04-ignore-distress-call
```

This writes `report.txt` and prints a link to the Refit bug form with the short answers filled in. Nothing is ever sent for you. Windows user names are taken out of the report, but read it through before you share it.

## Add a test

The easy way is a `.live` file: a few plain lines such as `jump Quwotlh`, `destroy enemies` and `expect Objective3_eState 2`. [Live control](docs/live-control.md) lists every command.

For anything it can't do, write the steps in the game's own script language, as the mission 4 tests do. Both kinds go in `harness/missions/<mission>/`.

- **Always write a test that plays the mission properly too.** If that one ends and yours doesn't, you know the mission stalled and not the test.
- The player's ship has no power in its warp drive at the start. The `warp` command takes care of that. In a script, load power setting 7 first.

## The fixes

The `fixes` folder says what to change and where, with only a few words of the original to find the place. This writes fixed copies of a mission's files, and leaves your own files alone:

```powershell
node tools\fixes.js <your Scripts folder> k22 <out folder>
```

| Mission | Fix | Seen in the game? |
|---|---|---|
| 1 | Scanning a probe says "probes" where it said "key probes" twice. | no, read in the script |
| 4 | Hailing Poktarl's fleet early no longer fails the mission. | yes, before and after |
| 4 | Skipping Halsey ends the mission as failed. It never ended before. | yes, before and after |
| 6 | The player can leave Resten after visiting it too early. The mission used to get stuck there. | yes, before and after |
| 12 | The debug version compiles again. | it builds, not played yet |
| 14 | Leaving the enemies at Korrok behind ends the mission as failed. It never ended before. | yes, before and after |
| 22 | Capturing Melkor's last ship counts. The story used to stop there. | yes, before and after |

## How it works

| Part | What it does |
|---|---|
| `dinput-stub/` | A stand-in for the game's mouse and keyboard library, used only in the test copy. In a test it plays input from a file. In debug mode it passes your real input through and adds the three hotkeys. Either way it writes the game's debug log and records crashes. |
| `play-debug.ps1`, `harness/build-debug.js`, `harness/watch-log.ps1` | Debug mode: start the game, build the debug missions, show the log. |
| `harness/live.js`, `harness/control.ps1` | Live control: the part inside the mission, and the window. |
| `harness/start-in-mission.js` | Changes the menu script so the game goes straight to one mission. |
| `harness/add-driver.js` | Adds the test steps to a mission's source before it's compiled. |
| `tools/` | Unpack a game file, preprocess mission source, list a compiled script, compare two scripts, find the number of every script command. |
| `map/` | What is known about the functions in `ka.exe`, and the script that has Ghidra name them. |
| `fixes/` | What to change in the missions, and where. |
| `src/` | The `play`, `explore`, `check`, `report` and `bugs` commands. `src/play/` is the pretend game. |

The released `ka.exe` 1.0.2 still has over 2,000 calls to its debug log, but the two functions that print it were emptied out. The stand-in library points them at a working one, in memory only. If the program isn't the version it knows, it leaves it alone and you get no log.

The developer menu and the frame rate are each one number in the game's memory, which nothing in the released game switches on. The menu's 16 lines are normal game commands that shipped without keys, so debug mode gives them keys while the menu is up. The hotkeys only listen while the game is the window in front.

An antivirus program may not like a home-made `dinput.dll`. You build it yourself from the source here, so you can check what it does.

## Known limits

- Tried on one PC only, with Windows 11 and dgVoodoo.
- Pictures taken from outside the game come out black. The ones the game takes itself (Ctrl+F12, or Print Screen) are fine.
- One test at a time in the real game. The pretend game has no such limit.

This was built with a lot of help from an AI tool (Claude), and checked by running it in the game.

## Licence

[MIT](LICENSE). It covers the code in this repository only, not the game or its scripts.
