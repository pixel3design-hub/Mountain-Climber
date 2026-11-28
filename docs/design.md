# Design notes

## Where the design lives

| File | What it owns |
|---|---|
| `src/ui/theme.rs` | `Tokens`: every colour, radius, gap and font size. Light and dark tables, plus `theme()` which builds the iced theme stock widgets inherit from. |
| `src/ui/style.rs` | Widget styles: `panel`, `inset`, `banner`, `tile`, `primary`, `ghost`, `danger`. They read `Tokens` and nothing else. |
| `src/ui/widgets/` | `key_tile`, `profile_rail`, `action_editor`, `icon_grid`. Composition only, no logic. |
| `src/ui/mod.rs` | Page layout: header, key grid, editor, footer. |

Nothing else in the app hardcodes a colour or a spacing value.

## Layout rules

The panel is a fixed box; content changes inside it and nothing outside moves.

- Every control has an explicit width (`LABEL_W`, `TEXT_W`, `PICK_W`, `SLIDER_W`
  in `action_editor.rs`, `CELL_PX` and `LIBRARY_W` in `icon_grid.rs`). No
  `Length::Fill` on inputs, sliders or pickers.
- Key tiles are a fixed height (`TILE_HEIGHT`) and always render the summary
  line, empty or not: a tile that grows would shift the whole grid. Upload
  progress is shown by the tile border, not by an extra line.
- Icon library cells are 52x52 with a 44x44 image centred inside, so a
  thumbnail can never change the cell's shape.
- Controls are grouped: left column `Etichetta` + `Azione` (type, then its
  fields in an inset box), right column `Icona`. Help text sits underneath.
- Verification: two screenshots a few hundred milliseconds apart must differ
  only inside the animated icon. That is the regression test for "the icons
  move".

## Changing how it looks

1. Edit the tables in `src/ui/theme.rs` (or add a third mode, e.g. high contrast).
2. If a widget needs a new shape, add a style function in `src/ui/style.rs`.
3. `cargo run -- --ui-preview` opens the window with fake content and no device,
   so you can iterate without the pad plugged in.

Colours are chosen for AA contrast against their own background: `text` on
`surface`, `text_muted` on `surface`, `accent_text` on `accent`.

## Where the logic lives

`src/core/` is device, config, actions, input injection, active-window tracking
and `update()`. It never imports `iced` and never imports `src/ui`. The
`tests/boundaries.rs` test fails the build if that ever changes, in either
direction: the UI may not spawn processes or touch the device either.

The shell (`src/main.rs`) is the only place that knows both halves: it turns
`core::Effect` values into device calls, action runs and window operations, and
it feeds device/tray/window events back in as `Message`s.

```
view(AppState) -> Element<Message>
        ^                    |
        |                    v
     AppState  <---  update(AppState, Message) -> Vec<Effect>
                             |
                             v
                 main.rs: device, injector, tray, D-Bus
```

## Swapping the toolkit

Everything iced-specific is in `src/ui/`, `src/main.rs`'s subscription/theme
glue, and the `Ui` enum. Replacing iced with Slint, egui or Qt/Kirigami means
rewriting `src/ui/` and those three glue points; `src/core/` compiles untouched,
and its tests keep passing.

## New since the first cut

| Piece | Where | Note |
|---|---|---|
| Installed app picker | `src/core/apps.rs` | parses `.desktop` files; the editor writes the stripped `Exec` line into a `Command` action |
| File dialogs | `src/core/dialogs.rs` | `kdialog` then `zenity`; runs on a worker thread, the result comes back as a `Message` |
| Audio outputs | `src/core/audio.rs` | `pw-dump` → `pactl` → `wpctl` for sinks, `pw-play` → `paplay` → `aplay` for playback |
| Animated icons | `src/core/anim.rs` (frames for the pad), `src/ui/anim.rs` (preview cache) | the pad has no timer: every frame is a full upload |
| Scene icon folders | `src/core/config.rs` | `icons/<scene>/`, listed as `scene/file.png` |
| Software replug | `src/core/device/usbreset.rs` | `USBDEVFS_RESET` on the usbfs node: sysfs `bind` is root-only, the USB node is not |
| Text typing | `src/core/input/layout.rs` | compiles the session keymap with `xkbcommon-dl` (dlopen, no build dependency) and only asks where a character lives; XKB keycodes get -8 to become evdev codes |

`src/core/anim.rs` and `src/ui/anim.rs` are deliberately separate: the pad needs
BGR buffers, the window needs RGBA handles, and neither should learn about the
other. The frame clock is a single counter in `AppState` that the 30 ms tick
advances.

## Assets

- App icon: `resources/icons/mountain-climber.png`.
- Pad keys: images in `~/.config/mountain-climber/icons/`, resized to 102x102 and
  converted to the pad's BGR order by `src/core/render.rs`. Without an icon the
  pad shows a numbered, colour-coded tile, so a fresh profile is never blank.
- Text on the pad is a 3x5 bitmap for the digits, drawn in `src/core/render.rs`:
  no font dependency for twelve numbers.
