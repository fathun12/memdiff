# MemDiff

A Windows tool that finds which code changes in a single-player game's memory when you turn on a trainer feature (FLiNG, Wand/WeMod, or others). Use the results as a starting point for your own trainer.

MemDiff only reads memory. It does not write to the game, inject DLLs, or unpack trainer files.

## Scope

For single-player or offline games only. Do not use it on online or multiplayer games.

Capturing is refused if a game module or running process name indicates EasyAntiCheat or BattlEye. Other anti-cheat systems are not detected, so choosing a safe target is your responsibility.

## Requirements

- 64-bit Windows
- A 64-bit game
- Administrator rights, if you get an access denied message

## Installation

Extract the zip to a writable folder and run `memdiff.exe`. Settings and exports are saved in the same folder.

The interface starts in Indonesian. To switch, open **Pengaturan** (Settings) and choose **English**.

## Usage

1. Start the game and get into gameplay. Do not open FLiNG or press Play in Wand yet.
2. On the **Process** page, pick the game. The main executable is selected by default. Pick another module if the code lives there, such as `GameAssembly.dll`.
3. On the **Capture** page, press **Capture A**.
4. Attach the trainer with all features off, then press **Capture B**.
5. Enter a feature name, turn on one feature, trigger its effect in game, then press **Capture C**.
6. Open the **Results** page.

For the next feature, turn off the previous one, take Capture B again, and repeat step 5.

All three captures must come from the same game session. If the game restarts, pick the process again and start from Capture A.

The feature list is kept when you change processes or retake Capture A. Press **Clear features** before working on another game.

## Hotkeys

| Action | Default |
|---|---|
| Capture A | Ctrl+Alt+F1 |
| Capture B | Ctrl+Alt+F2 |
| Capture C | Ctrl+Alt+F3 |

You can change them on the **Settings** page.

## Reading the results

The **Features** tab lists changes from B to C. The **Setup** tab lists changes from A to B.

Changed bytes no more than 8 bytes apart are merged into one entry.

| Value | Meaning |
|---|---|
| `NOP` | Instructions replaced with `90` |
| `E9` or `FF 25` | A jump, usually a hook. Its target address and code are shown |
| `Patch` | Any other byte change |
| `AOB +n` | Pattern of the original bytes. The change starts `n` bytes into the pattern |
| `*` | The area also changed during setup |

The AOB is built from Capture A, starts on an instruction boundary, and is unique within the module at capture time. No AOB is shown if a unique one cannot be built within 64 bytes.

The table truncates long byte strings. Use **Copy** (Markdown) or **Export** (JSON and Markdown, saved to the `exports` folder) to get them in full.

## Limitations

- Features that only change data, such as writing a value or a flag, are not detected.
- JIT code in Unity Mono or .NET games is not supported.

If Capture C finds no changes, the hook may have been installed during setup. Check the **Setup** tab.

## Tested

Capture, diff, AOB, and hook reading were tested on Ghost of Tsushima (PC, offline). AOBs were still found after restarting the game. Other games are untested.

## Building from source

Requires stable Rust and MSVC Build Tools with the Windows SDK.

```powershell
cargo test --workspace
cargo build --release
```

The output is `target\release\memdiff.exe`.

## License

[![Made with Slint](https://github.com/slint-ui/slint/blob/master/logo/MadeWithSlint-logo-whitebg.png?raw=true)](https://slint.dev)

The interface is built with Slint under the Slint Royalty-free License 2.0. MemDiff's own code has not been released under an open source license.