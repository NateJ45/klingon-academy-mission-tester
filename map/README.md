# A map of the game's program

What the parts of `ka.exe` 1.0.2 do, so an odd line in the log or a crash address can be traced to the code behind it. It only holds addresses, names and short notes. There is no game code in here.

| File | What it holds |
|---|---|
| `commands.tsv` | Every mission script command: its number in a compiled script, how many arguments it takes, whether it gives a value, and its function in the game. |
| `known.tsv` | Functions and memory locations worked out by hand. **Add yours here.** |
| `functions.tsv` | Every function with a known name, class or source file, and how it's known. Made by the script, so don't edit it. |
| `ranges.tsv` | Where each function starts and ends, for looking up a crash address. Also made by the script. |

So far, out of about 8,600 functions:

- **511 script commands** have a number, and 498 of those lead to a function in the game. The other 13 were left out of the released game. Every command that the 25 campaign missions use is in the table.
- **463 classes** have been found, with 1,108 functions that belong to them.
- 65 functions have a guessed name, and 38 more mention their source file.
- About 6,800 functions are still unknown.

## How sure is each name?

The last column of `functions.tsv` says where a name comes from.

- **script command:** certain. The game links the command's number to that function itself.
- **worked out by hand:** read in the code, and tried in the game where the note says what it does on screen.
- **in the class's table:** the game still carries its class names, and each class has a numbered table of functions. A name like `Sphere_1` means entry 1 in the table of `Sphere`. What the function does isn't known yet. If several classes share a function, it's listed under the one highest up.
- **names its source file:** the function mentions an original source file, such as `ship.cpp`. It's most likely from that file.
- **its own log message:** a guess, from a message that starts with a name. Those names start with `maybe_`. Some are really a word from the game's ship files, such as `maybe_ImmuneNormal`.
- **recognised library code:** Ghidra matched it to Microsoft's standard code. That's usually right.

Names from the script compiler are in small letters, because that's how the compiler stores them.

## Look something up

A crash report looks the address up by itself, and says which function it's in when the map knows it. By hand: find the last entry in `functions.tsv` at or before the address. To be certain, press G in Ghidra and type it.

## Build it yourself

You need [Ghidra](https://github.com/NationalSecurityAgency/ghidra/releases) and the Java version it asks for (Ghidra 12.2 needs Java 25). Run `setup.ps1` first.

```powershell
powershell -ExecutionPolicy Bypass -File map\build-map.ps1 -Ghidra C:\ghidra_12.2_PUBLIC -Projects C:\ghidra-projects
```

Then open `klingon-academy.gpr` from the projects folder in Ghidra to look around. The Ghidra project contains the game's code, so don't share it.

To make `commands.tsv` again:

```powershell
node tools\command-numbers.js <your Scripts folder> C:\Games\ka-test\ka.exe target\commands map\commands.tsv
```
