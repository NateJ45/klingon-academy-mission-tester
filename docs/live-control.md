# Live control: steer a mission while it runs

The debug missions follow a text file called `ka-live.txt` in the test copy's folder. Each new line is done within about a second. Three things write that file:

- **The live control window** that `play-debug.ps1` opens next to the game.
- **A test**, if it's a `.live` file (see below).
- **You**, in any text editor. Add lines at the end and save.

It builds into all 25 campaign missions, and has been tried in the real game in missions 6, 14 and 22.

## The window

Start debug mode with a mission, for example `play-debug.ps1 -Mission k16`. After the briefing, the window shows where you are. Press Alt+Tab to get to it, or put it on a second screen.

- **Jump there** takes you to another system at once. **Warp there** does it the normal way, so ships that follow you come along.
- **Fly to it, Hail, Destroy, Capture, Wreck** act on the ship you picked in the list.
- **Safe on** makes your ship invulnerable.
- **Objectives** shows each objective as it changes. Double-click one to fill in the command that marks it as passed.
- **Mission values** lists every value the mission's script keeps, with the one before it if it changed. Open the tab again to refresh it. Double-click one to change it.
- **Save this spot** writes the mission's values and your system to `game-data\spots`. **Load a spot** puts them back, and `play-debug.ps1 -Mission k16 -Spot <file>` starts there.

A saved spot is not a full save game. It doesn't bring back which ships were destroyed, their damage or where they were, so a system you had cleared is full again. It leaves out the values that point at ships or say which systems were visited. It's meant for getting to a scene quickly.

## The commands

| Command | What it does |
|---|---|
| `jump <system>` | Goes there at once. Ships that follow you stay behind. |
| `warp <system>` | Warps the way a player does, so ships that follow you come along. Takes longer. |
| `mapwarp <system>` | Warps the way the map screen does: only the system is given, and the game picks the place. |
| `power <1 to 8>` | Chooses a power setting, numbered as in the Engineer menu: 1 is Battle Standard, 8 is Warp Out. |
| `engage <system>` | Asks for a warp once, like the Engage button on the helm screen, with the power and throttle as they are. The other two warp commands give the warp engines power first. |
| `flyto <system> <x> <y> <z>` | Warps to an exact spot in another system, like the number menu does. The system name has to be one word. |
| `hop <x> <y> <z>` | Warps to an exact spot in this system. |
| `destroy <ship>`, `destroy enemies` | Destroys one ship, or every enemy here. |
| `capture <ship>` | Does what the game does when your marines take a ship. |
| `wreck <ship>` | Turns it into a wreck. |
| `near <ship>` | Moves your ship next to it. Many scenes start when you get close to someone. |
| `hail <ship>` | Hails it. |
| `spawn enemy <class>`, `spawn friend <class>` | Makes a new ship near you. The class names are in the mission source, such as `KDNC IKS pumwI'`. |
| `set <value> <new value>` | Changes a value of the mission's script. |
| `objective <state> <name>` | Changes how an objective is shown: 0 not decided, 2 passed, 5 failed. The mission often keeps its own value too, so you may need `set` as well. |
| `safe on`, `safe off` | Makes your ship invulnerable, or not. |
| `speed <1 to 8>` | Speeds up the game. 1 is normal. Voices don't speed up. |
| `slow <1 to 8>` | Slows the game down, so each frame covers less game time. `slow 4` at 60 frames per second takes steps about as small as 240 frames per second does. |
| `notimelimit` | Turns off the mission's time limit. |
| `values`, `look` | Lists the mission's values, or the ships here, in the log. |
| `wait <seconds>` | Waits, in game time. |
| `expect <value> <what it should be>` | Checks a value. `expect system Korrok` checks where you are. |
| `until <value> <what it should be>` | Waits until a value is right, for up to 3 minutes. Safer than a fixed `wait` when ships have to fly somewhere first. |
| `ending <seconds>` | Checks that the mission gets an ending within that time. |
| `done` | Ends a test. |

Names have to be written exactly as the game has them. Lines that start with `#` are notes. Everything it does is in the log, in lines that start with `LIVE`.

## Write a test in a few lines

Save it as `harness/missions/<mission>/<name>.live`:

```text
# Capturing the last of Melkor's ships at Quwotlh should count the same as destroying it.
safe on
jump Quwotlh
wait 3
destroy IKM voyje
wait 3
destroy IKM Qinguq
wait 3
capture IKM tanu vop
wait 1
expect Objective3_eState 2
done
```

Run it in the game with `harness\test-mission.ps1 -Mission k22 -Test last-ship-captured`. The test passes if every `expect`, `until` and `ending` is right. Add `-Fixed` to run it with the fixes from the `fixes` folder, and `-Speed 4` for a quick look. Repeat the test at normal speed before you trust the result, because voices don't speed up with the clock.

## Try it at another frame rate, or with an older clock

`test-mission.ps1` can change three things about the PC the game thinks it's on. Every run also prints the frame rate it really had, because the settings alone don't tell you.

| Option | What it does |
|---|---|
| `-Fps 30` | Holds the game to 30 frames per second. Without it there is no limit from us, but the graphics wrapper or Windows may still set one. |
| `-Uptime 100` | Pretends Windows has been on for 100 hours longer. |
| `-Wrap 90` | Makes the script engine's clock go back to zero 90 seconds after the game starts. On a normal PC that happens every 71.6 minutes. |

To check a mission for frame rate trouble, run the same test at `-Fps 30` and without a limit, and compare. Do each at least three times before you blame the frame rate: battles have luck in them.

### Warps that never end at small time steps

In December 2026 a player at about 245 frames per second flew mission 6 and entered Janus, but the warp never ended. We haven't reproduced that exact flight. We did get a warp inside Janus to stop dead, by making the time steps as small as theirs with `slow 4` at 60 frames per second:

| Clock | Warp from 14020397 545376 8559800 to 13454712 -20309 8559800 |
|---|---|
| Normal, about 20 ms of game time per frame | Finished, 2 of 2, in about 8 seconds. Four other short warps nearby finished too |
| `slow 4`, about 5 ms | Didn't finish, 2 of 2, where about 33 seconds should have been enough. One was given 47 seconds. The other had more than two minutes, and stopped dead about 47,700 units short |

Both warps finished within six seconds once the clock went back to normal. We haven't measured step sizes in between. This was done with a slowed clock, not at a real 245 frames per second. To repeat it, start the `hop` and give `slow 4` as soon as the log says "OK to warp out". The log has an `AT x y z` line whenever your ship has moved more than 1,000 units, up to four times a second, and "AFTERWARPIN" when a warp ends.

In debug mode the log also has a `KEY` line for each number key you press while the game is in front, so a menu choice can be repeated later.

A conversation stops the game's clock until someone answers. An unattended test has nobody to answer, so do the check before the conversation starts.

## How it works

`harness/live.js` adds a few procedures to the mission's source before it's compiled. They use the game's own script commands, so nothing in the program is changed. `harness/hook.js` finds the place where the briefing ends, and the names of the mission's values.
