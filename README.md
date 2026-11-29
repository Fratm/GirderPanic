# Girder Panic

An arcade climbing game in Rust, in the spirit of the early-80s barrel-dodging
classics. Big Bolt the robot has grabbed Pixel the pup and is hurling barrels
down a construction site. You're Mack, the construction worker, and you have to
climb up and get Pixel back.

* 8 bundled stages: 4 "classic-style" (girders, conveyors, lifts, rivets) plus 4 harder remixes
* Built-in level editor with save/load, undo, test play
* Local top-10 leaderboard with 3-letter initials
* Attract mode: title, an autopilot demo, the hall of fame and a how-to page cycle when nobody's playing
* No asset files: all graphics are drawn in code, and all sound effects are synthesised at start-up

## Building

Needs a stable Rust toolchain (edition 2024, so Rust 1.85 or newer).

### Linux

```sh
# Fedora / Rocky / Alma
sudo dnf install libX11-devel libXi-devel mesa-libGL-devel alsa-lib-devel
# Debian / Ubuntu
sudo apt install libx11-dev libxi-dev libgl1-mesa-dev libasound2-dev

cargo build --release
./target/release/girder-panic
```

### Windows / macOS

`cargo build --release` works as-is; no extra system packages are needed.
On Windows the release build doesn't open a console window.

### Tests

```sh
cargo test --release
```

The tests parse every bundled level, check that every ladder lands on a girder,
and simulate a full playthrough of all 8 stages with hazards turned off to prove
each one can be finished. `cargo test --release hazard_stats -- --ignored --nocapture`
runs the demo autopilot 40 times per stage with real hazards and prints survival stats.

## Controls

| Key | Action |
|---|---|
| Arrows / WASD | Walk, climb ladders |
| Space / Z / X | Jump |
| P | Pause |
| M | Mute |
| F11 | Fullscreen |
| Esc | Leave the game (or quit from the title screen) |

## Rules

* Jump over barrels, fireballs and springs for 100 points.
* A hammer gives you 9 seconds of smashing (300 per barrel, 500 per blue barrel or fireball). You can't climb or jump while holding it.
* Falling more than a short hop kills you, and so does riding a lift into the top of its shaft.
* Reach stages: get to Pixel. Rivet stages: walk over every yellow rivet.
* Whatever is left on the bonus timer is added to your score when you clear a stage. If it reaches 0, you lose a life.
* 3 lives, and one extra at 10,000. After stage 8 the game loops, about 15% faster each time.

## Level editor

Main menu → **LEVEL EDITOR**. Press **F1** inside the editor for the full key list.

| Key | Tool |
|---|---|
| 1 | Girder: drag to draw it; slopes are allowed |
| 2 | Conveyor: drag to draw it; **D** flips the direction |
| 3 / 4 | Ladder / broken ladder: click between two girders and it sizes itself |
| 5 | Lift: drag a vertical shaft |
| 6 / 7 / 8 / 9 | Rivet / hammer / gem / oil drum |
| 0 | Spring drop line |
| P / B / V | Hero start / Big Bolt / Pixel (the goal) |

Right-click or **Del** deletes whatever is under the cursor. Hover a conveyor
or lift and press **+/-** to change its speed (**Shift +/-** changes the number
of cars on a lift). **Tab** opens the settings: name, goal type, barrel rate,
max fireballs, spring rate, conveyor flip interval and bonus timer. **T** test-plays
the level, **Ctrl+S** saves, **Ctrl+O** opens, **Ctrl+N** starts a new level and **Ctrl+Z** undoes.

Your levels appear in **SELECT LEVEL**, marked with `*`.

## Where things are saved

| OS | Folder |
|---|---|
| Linux | `$XDG_DATA_HOME/girder-panic` (default `~/.local/share/girder-panic`) |
| macOS | `~/Library/Application Support/girder-panic` |
| Windows | `%APPDATA%\girder-panic` |

Set `GIRDER_PANIC_DIR` to put the data somewhere else. `scores.txt` holds the
leaderboard and `levels/*.lvl` holds your levels. If the game crashes,
including at start-up before the window appears, the error is written to `crash.log` there.

## Level file format

Levels are plain text, so you can edit them by hand. See `levels/` for the
bundled ones and the top of `src/level.rs` for the full spec. Object y values
are the floor they stand on, and they get snapped to the nearest girder when the
level loads, so you don't need exact coordinates on sloped girders.

```text
name My Level
goal reach                 # or: rivets
player 60 628
boss 80 196
captive 280 112
barrels 2.6                # seconds between barrels (0 = off)
fire 3                     # max fireballs
plat 0 628 560 616         # x1 y1 x2 y2 [conveyor speed]
ladder 470 554 618 [broken]
lift 170 200 640 -42 3 44  # x top bottom speed(-up) cars width
```

## Source layout

```
src/main.rs    window, screens, attract mode, menus, initials entry
src/game.rs    physics, hazards, scoring, demo autopilot, tests
src/level.rs   level model, .lvl parser/writer, bundled levels
src/editor.rs  level editor
src/draw.rs    procedural sprites and text
src/sound.rs   synthesised sound effects
src/store.rs   leaderboard and level files on disk
levels/        bundled stages (compiled into the binary)
```
