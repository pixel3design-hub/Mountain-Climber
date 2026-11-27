#!/usr/bin/env python3
"""Minimal Linux driver for the Mountain DisplayPad (USB 3282:0009), 12 keys, 102x102 displays.

Protocol notes (reverse engineered by JeLuF/mountain-displaypad and BaseCamp-Linux):
  IF0 (keyboard HID)  - output report 3 = {0x03, 0x01} arms key reporting
  IF1 (raw, no driver) - interrupt OUT EP 0x02, display pixel streams
  IF3 (vendor HID)     - 64-byte commands + key events back

Usage:
  python displaypad.py selftest          # no hardware needed
  python displaypad.py icons             # write numbered placeholder icons into icons/
  python displaypad.py show              # push icons/00.png .. icons/11.png
  python displaypad.py keys              # print key presses, run nothing
  python displaypad.py run               # upload icons, then run commands from keys.json
  python displaypad.py brightness 50

Deps: hidapi, pyusb, Pillow (images only). Needs 99-mountain.rules installed.
"""

import json
import os
import subprocess
import sys
import time
from collections import deque

VID, PID = 0x3282, 0x0009
IF_KBD, IF_PIXELS, IF_CMD = 0, 1, 3
EP_DISPLAY = 0x02

NUM_KEYS = 12
ICON = 102
PIXELS = ICON * ICON * 3  # BGR, 31212 bytes
CHUNK = 1024
HEADER = 306  # pixels start here in the transfer payload
PAYLOAD = 31 * CHUNK  # 31744

# 65 bytes each: leading 0x00 is the report-ID byte hidapi requires on write.
INIT_MSG = bytes.fromhex(
    "0011800000010000000000000000000000000000000000000000000000000000"
    "00000000000000000000000000000000000000000000000000000000000000"
    "0000"
)
IMG_MSG = bytearray.fromhex(
    "0021000000FF3d00006565000000000000000000000000000000000000000000"
    "00000000000000000000000000000000000000000000000000000000000000"
    "0000"
)
KEY_REPORT = bytes([0x03, 0x01])  # report 3 on IF0: start reporting key events

# Which report byte/bit each key is. K1-K7 in byte 42, K8-K12 in byte 47.
KEY_MAP = [(42, m) for m in (0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80)] + [
    (47, m) for m in (0x01, 0x02, 0x04, 0x08, 0x10)
]

HERE = os.path.dirname(os.path.abspath(__file__))
ICONS = os.path.join(HERE, "icons")
KEYS = os.path.join(HERE, "keys.json")


def decode(report):
    """Key indexes (0-11) set in a 64-byte key-event report."""
    return [i for i, (b, m) in enumerate(KEY_MAP) if len(report) > b and report[b] & m]


def _open(path):
    import hid

    if hasattr(hid, "Device"):  # apmorton `hid`
        d = hid.Device(path=path)
        d.nonblocking = False
        return d
    d = hid.device()  # cython `hidapi`
    d.open_path(path)
    d.set_nonblocking(0)
    return d


def _read(dev, n=64, ms=200):
    # positional: both hidapi flavours take (length, timeout_ms/None)
    return list(dev.read(n, ms))


class Pad:
    def __init__(self):
        import hid
        import usb.core
        import usb.util

        paths = {d["interface_number"]: d["path"] for d in hid.enumerate(VID, PID)}
        if IF_CMD not in paths:
            sys.exit("DisplayPad not found (plugged in? udev rule installed?)")
        try:
            self.hid = _open(paths[IF_CMD])
        except Exception as exc:
            sys.exit(f"cannot open the pad ({exc}) - install 99-mountain.rules, see README")
        self.usb = usb.core.find(idVendor=VID, idProduct=PID)
        if self.usb is None:
            sys.exit("DisplayPad not visible to libusb")
        try:
            usb.util.claim_interface(self.usb, IF_PIXELS)
        except Exception as exc:
            sys.exit(f"cannot claim interface 1 ({exc}) - install 99-mountain.rules, see README")
        try:  # SET_IDLE on the pixel interface; not every firmware supports it
            self.usb.ctrl_transfer(0x21, 0x0A, 0, IF_PIXELS, None, timeout=500)
        except Exception:
            pass
        self._arm_keys(paths.get(IF_KBD))
        self.pending = deque()
        self._init()
        self.held = set()
        self.pressed = set()

    def _arm_keys(self, path):
        # IF0 has no OUT endpoint: usbhid turns this output report into the
        # SET_REPORT control transfer the pad needs before it reports keys.
        if path is None:
            return
        try:
            kbd = _open(path)
            kbd.write(KEY_REPORT)
            kbd.close()
        except Exception as exc:
            print(f"warning: key interface not armed ({exc}); keys may stay dead")

    def _init(self):
        for _ in range(60):
            try:
                self.hid.write(INIT_MSG)
            except Exception:
                time.sleep(0.01)
                continue
            # The pad interleaves key-event reports (0x01 ...) with its replies,
            # so keep reading until the deadline instead of one read per attempt.
            deadline = time.monotonic() + 0.5
            while time.monotonic() < deadline:
                r = _read(self.hid, 64, 50)
                if not r:
                    continue
                if bytes(r[:5]) == INIT_MSG[1:6]:
                    time.sleep(0.25)  # display engine is not ready right after the ack
                    return
                if r[0] == 0x01:
                    self.pending.append(r)
            time.sleep(0.01)
        sys.exit("DisplayPad did not answer INIT (try unplugging and replugging it)")

    def _expect(self, pred, tries, what):
        for _ in range(tries):
            r = _read(self.hid, 64, 200)
            if not r:
                continue
            if r[0] == 0x01:
                self.pending.append(r)
            elif pred(r):
                return
        raise RuntimeError(f"no reply while waiting for {what}")

    def image(self, key, bgr):
        if len(bgr) != PIXELS:
            raise ValueError(f"expected {PIXELS} BGR bytes, got {len(bgr)}")
        msg = bytearray(IMG_MSG)
        msg[5] = key
        self.hid.write(bytes(msg))
        self._expect(lambda r: r[:3] == [0x21, 0x00, 0x00], 50, f"key {key} ready")
        payload = bytearray(PAYLOAD)
        payload[HEADER:HEADER + PIXELS] = bgr
        for off in range(0, PAYLOAD, CHUNK):
            self.usb.write(EP_DISPLAY, bytes(payload[off:off + CHUNK]), timeout=2000)
        self._expect(lambda r: r[:3] == [0x21, 0x00, 0xFF], 100, f"key {key} transfer")

    def brightness(self, percent):
        buf = bytearray(64)
        buf[0], buf[1], buf[4] = 0x12, 0x03, max(0, min(100, int(percent)))
        self.hid.write(bytes(buf))

    def presses(self, ms=200):
        """Yield key indexes as they go down (edge-triggered, so no repeats)."""
        while True:
            if self.pending:
                report = self.pending.popleft()
            else:
                report = _read(self.hid, 64, ms)
                if not report or report[0] != 0x01:
                    continue
            current = set(decode(report))
            for key in sorted(current - self.held):
                yield key
            self.held = current


def to_bgr(path, rotate=0):
    from PIL import Image

    im = Image.open(path).convert("RGB").resize((ICON, ICON), Image.LANCZOS)
    if rotate:
        im = im.rotate(-rotate)
    r, g, b = im.split()
    return Image.merge("RGB", (b, g, r)).tobytes()


def make_icons():
    from PIL import Image, ImageDraw

    os.makedirs(ICONS, exist_ok=True)
    for i in range(NUM_KEYS):
        img = Image.new("RGB", (ICON, ICON), (16, 17, 22))
        draw = ImageDraw.Draw(img)
        draw.rectangle([5, 5, ICON - 6, ICON - 6], outline=(60, 120, 200), width=2)
        draw.text((ICON // 2 - 12, ICON // 2 - 4), f"M{i + 1}", fill=(230, 230, 235))
        img.save(os.path.join(ICONS, f"{i:02d}.png"))
    print(f"wrote {NUM_KEYS} icons to {ICONS}")


def show(pad, only=None):
    icon, missing = {}, 0
    for i in range(NUM_KEYS):
        path = os.path.join(ICONS, f"{i:02d}.png")
        if only is not None and i != only:
            continue
        if not os.path.exists(path):
            missing += 1
            continue
        icon[i] = path
    if missing:
        print(f"{missing} icons missing (python displaypad.py icons)")
    for i, path in icon.items():
        pad.image(i, to_bgr(path))
    print(f"pushed {len(icon)} image(s)")


def load_actions():
    try:
        with open(KEYS, encoding="utf-8") as fh:
            raw = json.load(fh)
    except FileNotFoundError:
        return {}
    return {int(k): v for k, v in raw.items() if not str(k).startswith("_")}


def dispatch(actions, key):
    cmd = actions.get(key)
    if not cmd:
        return
    print(f"[M{key + 1}] {cmd}", flush=True)
    subprocess.Popen(cmd, shell=True)  # ponytail: shell is the whole action model


def selftest():
    assert len(INIT_MSG) == 65 and INIT_MSG[0] == 0
    assert len(IMG_MSG) == 65 and IMG_MSG[1] == 0x21
    assert PAYLOAD == 31 * CHUNK and HEADER + PIXELS <= PAYLOAD
    assert len(KEY_MAP) == 12 and len(set(KEY_MAP)) == 12
    report = [0] * 64
    report[0] = 0x01
    report[42] = 0x02 | 0x80  # M1, M7
    report[47] = 0x01 | 0x10  # M8, M12
    assert decode(report) == [0, 6, 7, 11], decode(report)
    assert decode([0x01, 0x00]) == []  # short report must not raise
    assert decode([0x00] * 64) == []
    print("selftest ok")


def main(argv):
    cmd = argv[1] if len(argv) > 1 else "run"
    if cmd == "selftest":
        return selftest()
    if cmd == "icons":
        return make_icons()
    if cmd in ("show", "keys", "run", "brightness"):
        pad = Pad()
        if cmd == "show":
            return show(pad, int(argv[2]) if len(argv) > 2 else None)
        if cmd == "brightness":
            return pad.brightness(int(argv[2]) if len(argv) > 2 else 50)
        if cmd == "run":
            show(pad)
        actions = load_actions() if cmd == "run" else {}
        for key in pad.presses():
            print(f"M{key + 1}", flush=True)
            dispatch(actions, key)
        return
    sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv)
