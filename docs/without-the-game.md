# Play a mission without the game

`ka-tools play` and `ka-tools explore` run a mission's compiled script by themselves, against a pretend game. There's no picture, no flying and no waiting: a full playthrough takes a few milliseconds.

It answers one question very fast: **what does the script do if things happen in this order?** That's where most of the original missions' bugs are.

## Get the scripts ready

```powershell
node tools\build-plain.js <your Scripts folder> target\scripts
node tools\build-plain.js <your Scripts folder> target\scripts-fixed -fixes
```

Run `setup.ps1` first, because the missions share some values that come from your game's files.

## Look for dead ends

```powershell
cargo run --release -- explore target\scripts\k04\k04x.int 2000
```

It plays the mission 2,000 times. Each time it warps, hails, scans, destroys, captures, loses ships and waits in a different order. Then it lists every way the mission can turn out, with the shortest route to each one.

- **DEAD END** means the mission never ended, and 12 more tries from that point didn't find an ending either. Those are the ones to look at.
- **This still ends it** means the mission is only waiting for something. It lists the steps, and then every system is visited once more.
- **Problems in the script** lists orders to ships that aren't there and similar slips.

The result is a lead, not proof. **Always check it in the real game** before you call it a bug.

## Replay one route

Put the steps in a text file, one per line, and play it:

```text
warp Bernard
clear
warp Schroeder
wait 900
```

```powershell
cargo run --release -- play target\scripts\k04\k04x.int steps.txt
```

The steps are `wait <seconds>`, `warp <system>`, `hail`, `scan`, `destroy`, `capture` or `lose <ship>`, `clear` (every enemy here), `cloak`, `uncloak`, and `answer <number>` for a conversation. A script that was built with live control can also follow a [`.live` file](live-control.md).

## How far to trust it

It was compared with real runs of the game:

- Mission 4: it finds the known dead end, finds none in the fixed mission, and agrees with the game on hailing the fleet early.
- Mission 14: it found by itself that leaving the enemies at Korrok behind leaves the mission without an ending. The game then did the same.
- Mission 22: it showed that capturing the last enemy ship never counts. The game did the same.

What it leaves out:

- Flying, distances, damage and the computer players' decisions. Ships only do what the script tells them. A mission that waits for a ship to get close can look stuck when it isn't. Missions 5, 7 and 20 don't reach an ending in a plain playthrough yet, so ignore their dead ends.
- Good play. It does things at random, so in some missions it never gets a pass. That says nothing about the mission. Only look at runs that never end.
- A few script commands it doesn't know. It answers those with 0 and lists them at the end.
