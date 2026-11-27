//! Wire format of the Mountain DisplayPad. Nothing here talks to hardware.
//!
//! Reverse engineered by `JeLuF/mountain-displaypad` (Node.js) and
//! `ramisotti13-eng/BaseCamp-Linux` (Python); re-verified on the device while
//! porting `legacy/displaypad.py`.

use image::imageops::FilterType;

pub const VID: u16 = 0x3282;
pub const PID: u16 = 0x0009;

/// Raw interface with the display endpoint and no kernel driver.
pub const IF_PIXELS: u8 = 1;
/// Interrupt OUT endpoint that carries the pixel streams.
pub const EP_DISPLAY: u8 = 0x02;
/// Interface that answers commands and reports key presses, via hidraw.
pub const IF_CMD: u8 = 0x03;
/// Keyboard HID interface, armed so the pad reports its keys.
pub const IF_KBD: u8 = 0x00;

pub const NUM_KEYS: usize = 12;
pub const ICON: u32 = 102;
/// 102x102 pixels, 3 bytes each, blue-green-red order.
pub const PIXELS: usize = ICON as usize * ICON as usize * 3;
pub const CHUNK: usize = 1024;
/// Where the BGR pixels start inside the 31744-byte transfer payload.
pub const HEADER: usize = 306;
pub const PAYLOAD: usize = 31 * CHUNK;

/// Padding around icons whose aspect ratio is not 1:1.
const BACKGROUND: [u8; 3] = [14, 16, 20];

/// 65 bytes: the leading `0x00` is the report-ID byte HID libraries require on
/// write. On a raw hidraw fd it must be dropped, so always send `&MSG[1..]`.
pub const INIT_MSG: [u8; 65] = [
    0x00, 0x11, 0x80, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00,
];

/// Image command template; byte 5 (index 4 once the report ID is dropped) is the
/// key index.
pub const IMG_MSG: [u8; 65] = [
    0x00, 0x21, 0x00, 0x00, 0x00, 0xff, 0x3d, 0x00, 0x00, 0x65, 0x65, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00,
];

/// Brightness command: `12 03 00 00 <percent>`, zero padded to 64 bytes.
///
/// This is the buffer the vendor tool writes, byte for byte. hidapi on Linux
/// hands buffers to `write()` unchanged (see `hid_write` in hidapi/linux/hid.c),
/// so the command byte really is 0x12 and the value lives at index 4.
pub fn brightness_command(percent: u8) -> [u8; 64] {
    let mut buf = [0u8; 64];
    buf[0] = 0x12;
    buf[1] = 0x03;
    buf[4] = percent.min(100);
    buf
}

/// Output report 3 on the keyboard interface. IF0 has no OUT endpoint, so the
/// kernel turns this write into a SET_REPORT control transfer.
pub const KEY_REPORT: [u8; 2] = [0x03, 0x01];

/// Report byte and bit of every key, M1..M12.
pub const KEY_MAP: [(usize, u8); NUM_KEYS] = [
    (42, 0x02),
    (42, 0x04),
    (42, 0x08),
    (42, 0x10),
    (42, 0x20),
    (42, 0x40),
    (42, 0x80),
    (47, 0x01),
    (47, 0x02),
    (47, 0x04),
    (47, 0x08),
    (47, 0x10),
];

/// The image command for `key`, already stripped of the report-ID byte.
pub fn image_command(key: u8) -> Vec<u8> {
    let mut msg = IMG_MSG;
    msg[5] = key;
    msg[1..].to_vec()
}

/// Transfer payload for one 102x102 BGR image.
pub fn image_payload(bgr: &[u8]) -> Vec<u8> {
    assert_eq!(
        bgr.len(),
        PIXELS,
        "image must be exactly {PIXELS} BGR bytes"
    );
    let mut payload = vec![0u8; PAYLOAD];
    payload[HEADER..HEADER + PIXELS].copy_from_slice(bgr);
    payload
}

/// Key indexes whose bit is set in a 64-byte key report.
pub fn decode(report: &[u8]) -> Vec<u8> {
    KEY_MAP
        .iter()
        .enumerate()
        .filter(|(_, (byte, mask))| report.get(*byte).is_some_and(|b| b & mask != 0))
        .map(|(key, _)| key as u8)
        .collect()
}

/// Convert an image to the pad's 102x102 BGR buffer: scaled to fit, centred on
/// a dark background, so a wide or tall icon is not stretched into a square.
pub fn to_bgr(img: &image::DynamicImage) -> Vec<u8> {
    let scaled = img.resize(ICON, ICON, FilterType::Triangle).to_rgb8();
    let mut canvas = image::RgbImage::from_pixel(ICON, ICON, image::Rgb(BACKGROUND));
    let x = (ICON.saturating_sub(scaled.width()) / 2) as i64;
    let y = (ICON.saturating_sub(scaled.height()) / 2) as i64;
    image::imageops::overlay(&mut canvas, &scaled, x, y);

    let mut out = Vec::with_capacity(PIXELS);
    for pixel in canvas.pixels() {
        let [r, g, b] = pixel.0;
        out.extend_from_slice(&[b, g, r]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::assertions_on_constants)]
    fn payload_has_room_for_the_image() {
        assert_eq!(PAYLOAD, 31 * CHUNK);
        assert!(HEADER + PIXELS <= PAYLOAD);
        assert_eq!(image_payload(&vec![7u8; PIXELS]).len(), PAYLOAD);
    }

    #[test]
    fn payload_places_pixels_at_offset_306() {
        let payload = image_payload(&vec![9u8; PIXELS]);
        assert_eq!(payload[HEADER], 9);
        assert_eq!(payload[HEADER - 1], 0);
        assert_eq!(payload[HEADER + PIXELS - 1], 9);
    }

    #[test]
    fn image_command_carries_the_key() {
        let cmd = image_command(5);
        assert_eq!(cmd.len(), 64, "report-ID byte must be stripped");
        assert_eq!(&cmd[..5], &[0x21, 0x00, 0x00, 0x00, 5]);
    }

    #[test]
    fn brightness_command_matches_the_vendor_buffer() {
        let buf = brightness_command(75);
        assert_eq!(buf.len(), 64);
        assert_eq!(&buf[..5], &[0x12, 0x03, 0x00, 0x00, 75]);
        assert!(buf[5..].iter().all(|byte| *byte == 0));
        assert_eq!(brightness_command(250)[4], 100, "clamped");
    }

    #[test]
    fn decode_maps_bits_to_keys() {
        let mut report = [0u8; 64];
        report[0] = 0x01;
        report[42] = 0x02 | 0x80; // M1 and M7
        report[47] = 0x01 | 0x10; // M8 and M12
        assert_eq!(decode(&report), vec![0, 6, 7, 11]);
        assert_eq!(decode(&[0x01, 0x00]), Vec::<u8>::new());
        assert!(decode(&[]).is_empty());
    }

    #[test]
    fn every_key_has_its_own_bit() {
        for (key, (byte, mask)) in KEY_MAP.iter().copied().enumerate() {
            for (other, (ob, om)) in KEY_MAP.iter().copied().enumerate() {
                if key != other {
                    assert!(
                        byte != ob || mask != om,
                        "keys {key} and {other} share byte {byte} bit {mask:02x}"
                    );
                }
            }
            let mut report = [0u8; 64];
            report[byte] = mask;
            assert_eq!(decode(&report), vec![key as u8]);
        }
    }

    #[test]
    fn a_wide_icon_is_letterboxed_not_stretched() {
        let wide = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
            200,
            100,
            image::Rgb([250, 250, 250]),
        ));
        let bgr = to_bgr(&wide);
        assert_eq!(bgr.len(), PIXELS);

        let pixel = |x: u32, y: u32| {
            let at = ((y * ICON + x) * 3) as usize;
            [bgr[at], bgr[at + 1], bgr[at + 2]]
        };
        assert_eq!(pixel(ICON / 2, ICON / 2), [250, 250, 250], "centre stays");
        assert_eq!(
            pixel(ICON / 2, 0),
            [BACKGROUND[2], BACKGROUND[1], BACKGROUND[0]],
            "top and bottom are background, not white"
        );
    }

    #[test]
    fn bgr_is_swapped_and_sized() {
        let img = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
            ICON,
            ICON,
            image::Rgb([10, 20, 30]),
        ));
        let bgr = to_bgr(&img);
        assert_eq!(bgr.len(), PIXELS);
        assert_eq!(&bgr[..3], &[30, 20, 10]);
    }
}
