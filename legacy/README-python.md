# DisplayPad on Linux

Minimal driver for the **Mountain DisplayPad** (USB `3282:0009`): 12 keys, one 102x102 display each.
Mountain is gone and Base Camp is Windows-only, but the device speaks plain HID plus one raw
interrupt endpoint, so it works fine without any vendor software.

`displaypad.py` is one file, ~300 lines: init handshake, image upload, key events, key -> shell
command. No GUI, no framework, everything replaceable.

## Install

```sh
sudo cp 99-mountain.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules && sudo udevadm trigger
```

Unplug and replug the pad afterwards. Runs need the three libs:

```sh
uv run --with hidapi --with pyusb --with pillow python displaypad.py run
```

## Use

```sh
python displaypad.py selftest      # decode + payload math, no hardware
python displaypad.py icons         # 12 numbered placeholder PNGs into icons/
python displaypad.py show          # push icons/00.png .. icons/11.png
python displaypad.py keys          # print presses only, useful while mapping
python displaypad.py run           # push icons, then execute keys.json
python displaypad.py brightness 50 # 0, 25, 50, 75 or 100
```

Edit `keys.json`: key index `0`..`11` -> any shell command. Wayland has `wtype` for keystrokes,
X11 has `xdotool`. Nothing else to configure.

> The 12 framebuffers live in the pad's RAM. Any replug, USB reset or `udevadm trigger`
> blanks every screen and it stays blank until images are pushed again. That is expected:
> re-run `show` (or `run`) and everything is back.

## Protocol, for when something breaks

| Interface | Endpoint | Used for |
|---|---|---|
| IF0 keyboard HID | no OUT ep | write output report 3 `03 01` to start key reports |
| IF1 raw, no kernel driver | interrupt OUT `0x02`, 512 B packets | display pixel streams |
| IF3 vendor HID | hidraw, 64 B reports | commands out, key events in |

* Init: write `00 11 80 00 00 01 ...` (65 B) to IF3, expect the first 5 bytes echoed back, then
  wait ~250 ms before the first image.
* Image: command `00 21 00 00 00 <key> ...` on IF3, wait for `21 00 00`, then stream `31 x 1024`
  bytes to `EP 0x02`; the 102x102 BGR image sits at offset 306. Wait for `21 00 FF` = done.
* Keys: report `01 ...` on IF3, bits in byte 42 (keys 1-7, masks `0x02..0x80`) and byte 47
  (keys 8-12, masks `0x01,0x02,0x04,0x08,0x10`). The report is the full held-key state, so
  presses are the bits that went from 0 to 1.
* Brightness: 64-byte `12 03 00 00 <percent>` on IF3.

Sources: `JeLuF/mountain-displaypad` (Node.js) and `ramisotti13-eng/BaseCamp-Linux` (Python, full
GUI, if you ever want pages, GIFs, widgets and per-key actions instead of this).
