Z-ROX trainer
=============

Z-ROX.exe puts the Z-ROX mod menu into the running game, whatever VIctory build runs it.
Nothing on disk is changed: no game files, no saves.

Needs: the your own copy of the game.


HOW TO USE
----------
1. Start the game the way you always do (any VIctory build, any launcher).
2. Double-click Z-ROX.exe (from any folder). It finds the running game and its game file
   by itself. You can also start it first: it waits for the game.
   Only if it can't tell, it asks for game.exe (the game, not victory.exe).
3. When it says "Z-ROX is in the game", open the menu:
   F4  or  RB + D-pad left (controller).

Menu controls: D-pad up/down (hold to scroll), A select, B back, LB/RB page up/down.
Keyboard: arrows, Enter, Esc, Page Up/Down.

Hotkeys: F5 spawn vehicle, F6 weapons, F7 clear wanted, F8 never wanted, F9 god mode,
F10 companion, F11 place a prop.


UPDATING WITHOUT RESTARTING THE GAME
-----------------------------------
Menu > "Unload Z-ROX" (last item on the main page), then run the new Z-ROX.exe.
Unload turns off what the trainer changed (traffic back, noclip off, own character back).


WHAT'S IN THE MENU
------------------
Player     health, invincible, ammo, stamina, fast run, proofs, no ragdoll, noclip
           Character: play as Jason / Lucia / Mandy, save the person nearest you and play
           as them, take clothes off / put them back, clothes one piece at a time
           (unnamed parts can be marked "Remember as clothing")
Vehicle    repair, flip, boost, invincible
Weapons    any weapon
World      waypoint teleport, time, weather, slow motion, clear area, skip mission or
           cutscene, No NPCs (no traffic, no parked cars, no people)

Character switch: the trainer remembers how Jason, Lucia and Mandy look once one of them
is near you (or is you). A character it hasn't seen yet can't be dressed and says so.


CONTROLLER
----------
On CGBJ builds with cgbj-controller-hold.patch applied, the menu buttons (D-pad, A, B,
LB, RB) go only to the menu while it is open. On other builds the menu still works, but
the game also reacts to those buttons.

Apply it in a CGBJ checkout:   git am cgbj-controller-hold.patch
(it changes crates/victory-hle/src/modules/gameinput.rs only).


LOG
---
zrox.log next to the game: what the trainer did, for bug reports.


BUILDING FROM SOURCE (folder "source")
-------------------------------------
Needs Rust (MSVC toolchain). Haxe 4 only if you change the menu's look (source\crates\zrox\menu).

  cd source\mods\examples\trainer   &&  cargo build --release
  cd source\mods\hotload            &&  cargo build --release
  cd source\mods\examples\kbm       &&  cargo build --release
  cd source                         &&  cargo build --release -p zrox-patch -p zrox-inject

The trainer and the menu are built into Z-ROX.exe (source\target\release\Z-ROX.exe).
zrox-patch.exe makes a patched copy of the game file instead, for launchers that start a
file of their own choosing.

Menu look:  run build.sh in source\crates\zrox\menu (Haxe 4 and Python), then rebuild
            the trainer and Z-ROX.exe.

License: GPL-3.0-or-later (LICENSE). If you share a changed Z-ROX.exe, share its source too.
