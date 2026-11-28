# Mountain Climber

<img src="icon.png" width="96" alt="Mountain Climber icon">

An app for the **Mountain DisplayPad**, the twelve-key pad with a 102x102 screen
under each key (USB `3282:0009`). Mountain closed, Base Camp only ever ran on
Windows, and the displays were left with no software. This drives the hardware
directly on Linux.

![The window](docs/img/finestra.png)

Twelve keys, each with its own icon, its own action, and scenes you can switch by
hand or automatically when you change application.

## What it does

- An icon per key: pick one from the library, drag files onto the window, or use
  the desktop's file dialog. PNG, JPG, GIF and WebP, resized to fit without
  stretching.
- Animated GIF and WebP icons loop on the pad. The pad has no timer, so every
  frame is an upload; one frame takes about 17 ms.
- Actions per key: a shortcut or a sequence of shortcuts, literal text, a command
  or one of the applications installed on the machine, a sound on a chosen output
  device, a scene switch, or the display brightness.
- Scenes ("profiles") with twelve keys each, and rules that switch scene when a
  given window gets focus on KDE Plasma. Rules can be added for any open window,
  including ones that are not in front of you.
- Runs in the tray, survives closing the window, and starts minimized at login.
- Recovers from a stuck pad by resetting it over USB, so unplugging the cable is
  no longer the first thing to try.

## Install

| Package | Command |
|---|---|
| Fedora, RHEL | `sudo dnf install ./mountain-climber-*.x86_64.rpm` |
| Debian, Ubuntu | `sudo apt install ./mountain-climber_*.deb` |
| Arch | `yay -S mountain-climber` (PKGBUILD in `packaging/`) |
| Any distro | `chmod +x Mountain-Climber-x86_64.AppImage && ./Mountain-Climber-x86_64.AppImage` |

The rpm, deb and AUR packages install `/usr/lib/udev/rules.d/99-mountain-climber.rules`
and reload udev. **Unplug and plug the pad back once** after installing, so the
new permissions apply.

An AppImage cannot install udev rules, because that needs root and files outside
the bundle. Run the helper inside it once:

```sh
./Mountain-Climber-x86_64.AppImage --appimage-extract
sudo ./squashfs-root/install-udev.sh
```

Two permissions matter. The pad needs read and write on its `hidraw` nodes plus
the raw USB interface that carries the pixels, and `/dev/uinput` is what lets the
app type shortcuts and text on both Wayland and X11. Both come from the same
rules file.

## First run

```sh
mountain-climber              # window
mountain-climber --minimized  # start in the tray, the mode to use at login
mountain-climber --ui-preview # fake content and no hardware, for working on the UI
```

Closing the window sends the app to the tray; the keys keep working. Quit from
the tray menu. To start it at login, drop this in
`~/.config/autostart/mountain-climber.desktop`:

```ini
[Desktop Entry]
Type=Application
Name=Mountain Climber
Exec=mountain-climber --minimized
```

## Using it

Click a key in the grid, choose an action type, fill in the fields, press `Prova`
to try it on the focused window and `Invia al pad` to update the key's screen.
Changes are saved as you make them.

The action types:

| Type | What it does |
|---|---|
| Scorciatoia | One or more combos separated by commas, e.g. `ctrl+shift+t, ctrl+s`, with a repeat count and a pause. Names: `ctrl alt shift meta`, letters, digits, `f1`-`f24`, arrows, `enter tab esc space backspace delete insert home end pageup pagedown`, `volumeup volumedown mute playpause nextsong previoussong`, and punctuation words like `minus` or `leftbrace`. |
| Testo | Types literal text. The key-to-character map comes from the session keymap, so the app never imposes a layout. A character the layout cannot produce is reported instead of guessed. |
| Comando o app | Pick one of the installed applications (read from `.desktop` files) or type any `sh -c` command. |
| Suono | A file chosen with the system dialog, a volume, and the output device to play it on. Falls back through `pw-play`, `paplay` and `aplay`. |
| Scena | Switches to another scene, icons included. |
| Luminosità | Screen brightness on the five levels the firmware accepts: 0, 25, 50, 75, 100. |

Icons live in `~/.config/mountain-climber/icons/`, with a subfolder per scene
(`icons/dev/`). The scene dropdown in the editor filters the library and decides
where imported files land.

### Scenes and automatic switching

A rule maps a window class to a scene. Add one by picking the window from the
open-window list, or by typing the class. Classes are what KDE calls
`resourceClass`: `firefox`, `kitty`, `org.kde.kate`. A rule matches the whole
class and its last segment, so `kate` finds `org.kde.kate`, and `*` works as a
wildcard (`jetbrains-*`).

The app pushes window activations from a small KWin script it loads at startup
(`resources/kwin-agent.js`), so this works on Plasma without extensions. On other
desktops the picker stays empty and scenes are switched by hand.

## Command line

```sh
mountain-climber --ctl show            # push the active scene's icons
mountain-climber --ctl keys            # print key presses, useful while mapping
mountain-climber --ctl brightness 50   # 0, 25, 50, 75 or 100
mountain-climber --ctl apps            # what the application picker sees
mountain-climber --ctl sinks           # what the audio picker sees
mountain-climber --ctl config          # scenes and rules as loaded, with warnings
mountain-climber --ctl reset           # software replug (only when the app is closed)
mountain-climber --ctl type "prova"    # type into the focused window, a typing test
mountain-climber --check-kwin          # try the KDE window bridge and report
MOUNTAIN_CLIMBER_TRACE=1 mountain-climber  # log every image upload and the pad's replies
```

`--ctl show` and `--ctl keys` want the window closed: one process owns the pad.

## When something goes wrong

**"DisplayPad not plugged in" while the pad is connected.** The command interface
lost its kernel driver, so there is no `hidraw` node to talk to. The app notices
the pad is on the bus and resets it over USB, which is what unplugging used to
achieve. The badge shows `riavvio del pad…` while it happens. After three failed
attempts it says so, and the header button **Riavvia pad** forces one more try.

**The icons vanish from the screens.** The pad keeps its framebuffers in RAM, so
any reset or replug blanks them. The app re-uploads as soon as the pad answers;
`mountain-climber --ctl show` forces it by hand.

**Shortcuts do nothing.** Almost always `/dev/uinput`. Check that the rules file
is installed and that the node is writable by your user; the app shows a warning
at the bottom of the window when the virtual keyboard is unavailable.

**Automatic scene switching does nothing.** Run `mountain-climber --check-kwin`. If
it reports the agent loaded, the bridge works and the problem is the rule or the
toggle. Otherwise the desktop is not KDE, and scenes stay manual.

**A character will not type.** The session layout has no key for it. That is
deliberate: the app will not invent a layout.

## The pad's protocol

Kept here because it took measuring, and because it is what to re-check when
something breaks.

| Interface | Endpoint | Used for |
|---|---|---|
| IF0, keyboard HID | no OUT endpoint | writing output report 3 (`03 01`) makes the pad report key presses |
| IF1, no kernel driver | interrupt OUT `0x02`, 512 B | display pixel streams |
| IF3, vendor HID | hidraw, 64 B reports | commands out, key events in |

- Init: write `11 80 00 00 01 …` (64 bytes) to IF3 and expect the first five
  bytes echoed, then wait about 250 ms before the first image.
- Image: `21 00 00 00 <key> …` on IF3, wait for `21 00 00`, stream `31 x 1024`
  bytes to endpoint `0x02` (102x102 BGR at offset 306), wait for `21 00 FF`.
- Keys: report `01 …` from IF3, bits in byte 42 (`0x02..0x80`, keys 1 to 7) and
  byte 47 (`0x01..0x10`, keys 8 to 12). The report holds the full held state, so
  a press is a bit going from 0 to 1.
- Brightness: `12 03 00 00 <percent>` on IF3, then the pad echoes the command.
- Software replug: `USBDEVFS_RESET` on `/dev/bus/usb/BBB/DDD`, which the udev rule
  makes writable for the session.

XKB keycodes are 8 higher than the evdev codes uinput wants. A character map read
from the wrong offset types the wrong letters, which is worth remembering.

## Build from source

```sh
cargo build --release
cargo test
sudo install -Dm755 target/release/mountain-climber /usr/local/bin/mountain-climber
sudo install -Dm644 resources/99-mountain-climber.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules && sudo udevadm trigger
```

Packages are built by the crates' own tools and one script:

```sh
cargo install cargo-deb cargo-generate-rpm
cargo build --release
cargo deb --no-build      # target/debian/
cargo generate-rpm        # target/generate-rpm/
./packaging/build-appimage.sh   # target/*.AppImage, needs appimagetool
makepkg -f                # in packaging/, on Arch
```

GitHub Actions builds all four on every pull request and attaches them to a
release when a `v*` tag is pushed.

The iced-based UI is isolated from the rest: `src/ui/` owns colours, spacing and
widgets, `src/core/` owns the device, the config, the input injection and the
update logic, and it never imports iced. A test fails the build if that ever
changes, in either direction. How to restyle the app or swap the toolkit is in
[docs/design.md](docs/design.md).

## Documentation

- [docs/manuale.md](docs/manuale.md) is the user manual, in Italian, with
  screenshots: install, first run, every action type, icons and animation, scenes,
  audio, config reference, troubleshooting, limits.
- [docs/design.md](docs/design.md) covers the layout of the code and where the
  design tokens live.
- `legacy/displaypad.py` is the first prototype, a Python file that documents the
  same protocol in the words the Rust code still uses.

## Credits

Protocol work by [JeLuF/mountain-displaypad](https://github.com/JeLuF/mountain-displaypad)
(Node.js) and [ramisotti13-eng/BaseCamp-Linux](https://github.com/ramisotti13-eng/BaseCamp-Linux)
(Python, full GUI). K2 (C#) settled the brightness command and its echo.

MIT licensed, see [LICENSE](LICENSE).
