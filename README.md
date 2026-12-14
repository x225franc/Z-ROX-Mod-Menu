# Z-ROX Mod Menu

A trainer / mod menu for **GTA VI** (single player), written in Rust. It is a fork of
[recklessfish's Z-ROX](https://git.gtahub.st/recklessfish/Z-ROX--mod-menu), extended with a large set
of extra cheats. **Single-player only. Not for online play.**

> **Legal notice.** This repository contains no game code, data, executables or keys, and gives no
> instructions for obtaining them. Use only game files you legally own and dumped yourself. Not
> affiliated with, endorsed by or sponsored by any game developer or publisher. All trademarks
> belong to their owners. Provided "as is", without warranty of any kind. Use at your own
> risk (back up your saves).

## Compatibility

Works with **VIctory**, **Larp** and **VODKA**: start the game the way you always do (any VIctory or Larp
build, any launcher), then run `Z-ROX.exe`. It finds the running game by itself.

### VODKA: as a native mod (`zrox.dll`)

VODKA loads every `.dll` in its `mods` folder before the game starts, so there is no need to run
`Z-ROX.exe` by hand:

1. Download `zrox.dll` from the [Releases page](https://github.com/x225franc/Z-ROX-Mod-Menu/releases/latest).
2. Close the game, copy it into the `mods` folder beside `vodka.exe` (VODKA launcher > Mods > Open
   folder) and keep **Native mods** switched on.
3. Start the game. About 25 seconds after the game image loads, open the menu with **F4**, or
   **RB + D-pad left** on a controller (XInput pads, such as Xbox-style ones, drive the menu with the
   D-pad, A and B; while it is open it keeps those buttons from the game).

`zrox-mod.log` (in the working folder of the process) says what the DLL did. `Z-ROX.exe` also works
with VODKA, run once the game is up. Both need the game build Z-ROX supports.

## Download

Get the latest `Z-ROX.exe` (or `zrox.dll`, for VODKA) from the [Releases page](https://github.com/x225franc/Z-ROX-Mod-Menu/releases/latest).
No installer, nothing else needed. To update without restarting the game: menu > "Unload Z-ROX",
then run the new `Z-ROX.exe`.

## What it is

Z-ROX puts a trainer menu into the running game. Nothing on disk is changed: no game files, no saves.
It works by calling the game's own script commands (by hash), the way the game's scripts do.

- Target: GTA VI, your own copy.
- Open the menu with **F4**, or **RB + D-pad left** on a controller.
  F10 companion, F11 place a prop, F12 entity inspector.

See [README-STEPS.md](README-STEPS.md) for usage and [docs/](docs) for the SDK documentation.

## Features

### Original trainer (upstream)
| Page | Contents |
|---|---|
| Spawn vehicle | Every vehicle in the game, searchable by name |
| Player | Heal, invincible, infinite ammo/stamina, fast run, bullet/fire/explosion/fall proofs, no ragdoll, noclip, character switch (Jason / Lucia / Mandy / saved people), clothes, relationship and criminal status |
| Vehicle | Repair, flip, boost, invincible, engine, more power |
| Weapons | Any weapon |
| World | Waypoint teleport, time, weather, slow motion, clear area, skip mission/cutscene, No NPCs |
| Money | Give cash, auto cash |

### Added in this fork (`mods/examples/trainer/src/cheats.rs`)
Ported from a community Cheat Engine table, used purely as a reference for which commands and
arguments to call.

| Page | Contents |
|---|---|
| Stealth & Police | Everyone ignores me, drop aggro now, friendly gangs (15 factions), silent footsteps, invisible, police dispatch off, no crime reports, set wanted level 0-6 |
| Player extras | Resurrect, infinite armour, infinite underwater breath, carry everything, clean player, 12 weapon loadouts, weapon damage multiplier (2x-100x), vision modes (night vision / full bright), first person view, no camera shake, mobile radio |
| Vehicle extras | Seatbelt, infinite fuel, auto-hotwire & unlock, anti-lockon & no explode on contact, bulletproof tyres, auto-repair, acceleration multiplier (1.5x-10x), no gravity, upgrades (nitro, bulletproof windows, tint) |
| World extras | Set the hour, lightning flash, reveal the full map |
| Teleport | Forward 5/10/25/50 m, save and return to a position, show coordinates, 25 location presets |
| Safe codes | Keypad and safe code reference list |

Toggles are re-applied every 500 ms while any is on (the game drops them on a new ped or vehicle).
"Unload Z-ROX" lifts every one of them.

### Not ported
Unlimited Focus (a machine-code patch, not a script command), Ram Traffic (raw physics/memory
offsets) and the live pointer/coordinate polling of the table.

## Building

Needs Rust (MSVC toolchain). Haxe 4 only to change the menu's look.

```sh
sh build.sh
# -> target/release/Z-ROX.exe   (trainer + menu built in)
# -> target/release/zrox-patch.exe
# -> target/release/zrox.dll    (the same Z-ROX as a native mod, for VODKA)
```

`build.sh` builds the trainer, `hotload` and `kbm` mods, then `zrox-patch`, `zrox-inject` and `zrox-vodka`.

## Repository layout

| Path | Role |
|---|---|
| `crates/zrox` | The mod SDK (entities, vehicles, world, menu, scheduler, script commands) |
| `crates/zrox-rt` | Runtime: hooks, command invocation, game image access |
| `crates/zrox-layout` | The game's layout tables (command hashes, signatures) |
| `crates/zrox-patch` | Links the trainer into the game image or a copy of the game file |
| `crates/zrox-inject` | `Z-ROX.exe`, puts the trainer into the running game (also a library) |
| `crates/zrox-vodka` | `zrox.dll`: the same, as a native mod for VODKA |
| `crates/zrox/menu` | The menu's look (Haxe, built to `menu.gfx`) |
| `mods/examples/trainer` | The trainer itself (menu pages and cheats) |
| `mods/examples/*` | Other example mods (teleports, photo mode, outfit editor, world editor, ...) |
| `docs/` | Architecture, interfaces, writing a mod, pitfalls |

## Credits

- **Z-ROX** original project and SDK: [recklessfish](https://git.gtahub.st/recklessfish/Z-ROX--mod-menu).
- The extra cheats in this fork are based on the ideas, command hashes and data tables of a community
  Cheat Engine table (a `.CT` file, with "Nod Menu" referenced in its comments). The table itself is
  **not** included here; credit to its author(s).
- Menu font: DejaVu Sans (see `crates/zrox/menu/DejaVu-LICENSE`).
- Fork changes by x225franc.

## License

GPL-3.0-or-later, see [LICENSE](LICENSE). This is a modified version of the upstream project; if you
share a built `Z-ROX.exe`, share its source too.
