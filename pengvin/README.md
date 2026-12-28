# Fire Rate Fix

Your guns fire at their real speed in GTA VI, whatever your FPS. Without it, automatic guns are slower at low FPS: the BZI Vatra fires 10 rounds a second at 20 FPS instead of 15.8.

**Linux version, beta.** It loads in the game, but the fire rate has not been measured on Linux yet. If a gun is too slow or too fast, please open an issue and attach the log: https://github.com/kGierek/fire-rate-fix/issues

## Settings

`FireRateFix.ini` appears in the mod's folder after the first start. Changes to `Enabled` and `Log` work at once, also in the game.

- `Enabled`: 1 on, 0 off
- `Log`: 1 writes to the log how fast each gun fired
- `Updates`: not used on Linux

## Log

`.pengvin/logs/fire-rate-fix.log` in the mods folder.

## Credits

- **lagman** (kGierek): this mod
- **seebeen**: the Linux version
- **PengVIn** (MIT, see `LICENSE-pengvin-mod`): the mod SDK

GPL-3.0-or-later, see `LICENSE`. Source: https://github.com/kGierek/fire-rate-fix
