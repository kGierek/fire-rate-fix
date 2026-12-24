# Fire Rate Fix

Your guns fire at their real speed in GTA VI, whatever your FPS. A plugin (`.asi`)
for **VISE** (recommended), also compatible with **ViceHook**.

## The bug

Every automatic gun has a fixed time between two shots. For the BZI Vatra it is 63.2 ms, which is
15.8 rounds a second. The game checks that timer only once per frame, so a gun can fire only on a
frame.

At 20 FPS a frame takes 50 ms. After a shot, the Vatra is not ready on the next frame (50 ms) and
fires on the one after it (100 ms), 36.8 ms late. The game even works out how late it was, but then
throws that away and starts the timer from zero. So every shot is late again: always 100 ms instead
of 63.2 ms, 10 rounds a second instead of 15.8.

It happens at every frame rate where the time between shots is not a whole number of frames, so
more FPS can even make a gun slower: the Vatra fires about 15 rounds a second at 30 FPS, but only
about 13 at 40.

**The fix:** after each shot, the mod starts the timer from the time the shot was late, not from
zero. At 20 FPS the Vatra then fires after 100, 50, 50, 100, 50, 50 ms and so on. Single shots still
wait for a frame, but the average is right.

Rounds a second, measured in the game:

| Gun | FPS | Without the mod | With the mod | Should be |
|---|---|---|---|---|
| BZI Vatra | 20 | 10.0 | 15.8 | 15.8 |
| BZI Vatra | 30 | 14.5 | 15.8 | 15.8 |
| BZI Vatra | 58 | 14.6 | 15.7 | 15.8 |
| Kozlov Hind | 20 | 9.2 | 10.0 | 10.0 |
| Kozlov Hind | 30 | 8.7 | 9.9 | 10.0 |
| Vom Feuer VF5C | 59 | 11.7 | 13.3 | 13.3 |

- No gun gets a higher fire rate than the game gives it. A burst can end up to one frame sooner
- Only the gun in your hand is changed, NPCs' guns are not.
- At very low FPS a very fast gun is still limited to one shot per frame
- What counts is real frames: frame generation does not change the fire rate

## Install

1. You need **VISE** (recommended, https://github.com/letilav0/VISE) or **ViceHook** (https://github.com/0x000NULL/vicehook).
2. Close the game and copy `FireRateFix.asi` to:
   - **VISE:** the `plugins` folder
   - **ViceHook:** the `mods` folder, next to `ViceHook.dll`

   Put it in only one of them.
3. Start the game. The mod is always on and has no menu.

To remove it, delete `FireRateFix.asi`, `.ini` and `.log`. It does not write to your saves.

## Settings

`FireRateFix.ini` appears next to the mod. Changes to `Enabled` and `Log` work at once, also in the game.

- `Enabled`: 1 on, 0 off
- `Log`: 1 writes to `FireRateFix.log` how fast each gun fired
- `Updates`: 1 asks GitHub when the game starts whether there is a newer version, and tells you in the game. It downloads nothing. 0 never goes online

## What has been tested

- In game: VISE 0.9.8, at 20 to 59 FPS: automatic guns, a pistol and a pump shotgun.
- Not yet: ViceHook without VISE. Reports are welcome.

## Reporting bugs

Open an issue and attach `FireRateFix.log`. Copy it **before starting the game again**: each
start overwrites it.

## Build

`sh build.sh` on Linux with Rust and mingw-w64. `sh test/run.sh <FireRateFix.dll>` tries it in a
made-up game under Wine.

## Credits

- **lagman** (kGierek): idea, testing, this mod
- **Kerosene**, **VISE** and **VIper**: where the game keeps the weapon in your hand
- **ViceHook** (Ethan Aldrich): the plugin loader

GPL-3.0-or-later, see `LICENSE`.
