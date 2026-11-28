//! Animated icons: the pad redraws a key as fast as the frames arrive, so a GIF
//! becomes a looping animation there.

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use image::codecs::gif::GifDecoder;
use image::codecs::webp::WebPDecoder;
use image::imageops::{self, FilterType};
use image::{AnimationDecoder, DynamicImage, Frame, ImageFormat, Rgba, RgbaImage};

use crate::core::device::protocol::{to_bgr, ICON};

/// Every frame is this wide and tall, matching the pad's keys (the UI uses it
/// to build iced image handles from the BGR buffers).
pub const SIZE: u32 = ICON;
/// More frames than this cost memory without being watchable on a key.
pub const MAX_FRAMES: usize = 64;
/// A zero GIF delay means "as fast as possible", which would starve the pad.
pub const MIN_DELAY_MS: u16 = 20;
/// Some GIFs carry seconds-long delays; the key should stay responsive.
pub const MAX_DELAY_MS: u16 = 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frames {
    /// 102x102 BGR buffers, ready for the pad.
    pub frames: Vec<Vec<u8>>,
    /// Per-frame duration in milliseconds, same length as `frames`.
    pub delays_ms: Vec<u16>,
}

/// `None` for static images and formats we cannot decode.
pub fn load(path: &Path) -> Option<Frames> {
    let format = ImageFormat::from_path(path).ok()?;
    // Animated WebP goes through `into_frames`, which `WebPDecoder` implements
    // in image 0.25; a still WebP simply yields one frame and `collect` rejects it.
    match format {
        ImageFormat::Gif => collect(GifDecoder::new(open(path)?).ok()?),
        ImageFormat::WebP => collect(WebPDecoder::new(open(path)?).ok()?),
        _ => None,
    }
}

/// Cheap enough for a full 12-key refresh: one decode per file, no caching.
///
/// Nothing in the tree calls this yet (icons go through [`load`]), so the
/// binary build would flag it as dead code without the `allow`.
#[allow(dead_code)]
pub fn is_animated(path: &Path) -> bool {
    load(path).is_some()
}

fn open(path: &Path) -> Option<BufReader<File>> {
    Some(BufReader::new(File::open(path).ok()?))
}

/// Drain the first [`MAX_FRAMES`] frames; anything under two frames is static.
fn collect<'a>(decoder: impl AnimationDecoder<'a>) -> Option<Frames> {
    let mut frames = Vec::new();
    let mut delays_ms = Vec::new();
    for frame in decoder.into_frames().take(MAX_FRAMES) {
        let frame = frame.ok()?;
        let (numer, denom) = frame.delay().numer_denom_ms();
        delays_ms.push(clamp_delay_ms(numer, denom));
        frames.push(to_bgr(&contain(frame)));
    }
    if frames.len() < 2 {
        return None;
    }
    Some(Frames { frames, delays_ms })
}

/// Frame duration in milliseconds, clamped to what a key can usefully play.
pub fn clamp_delay_ms(numerator: u32, denominator: u32) -> u16 {
    let ms = numerator.checked_div(denominator).unwrap_or(0);
    ms.clamp(MIN_DELAY_MS as u32, MAX_DELAY_MS as u32) as u16
}

/// Letterbox the frame into a 102x102 black canvas so it is not stretched.
fn contain(frame: Frame) -> DynamicImage {
    let source = frame.into_buffer();
    let (w, h) = (source.width(), source.height());
    let mut canvas = RgbaImage::from_pixel(ICON, ICON, Rgba([0, 0, 0, 255]));
    if w == 0 || h == 0 {
        return DynamicImage::ImageRgba8(canvas);
    }
    let scale = (ICON as f32 / w as f32).min(ICON as f32 / h as f32);
    let nw = ((w as f32 * scale).round() as u32).clamp(1, ICON);
    let nh = ((h as f32 * scale).round() as u32).clamp(1, ICON);
    let scaled = imageops::resize(&source, nw, nh, FilterType::Triangle);
    imageops::replace(
        &mut canvas,
        &scaled,
        i64::from((ICON - nw) / 2),
        i64::from((ICON - nh) / 2),
    );
    DynamicImage::ImageRgba8(canvas)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::codecs::gif::{GifEncoder, Repeat};
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    const SIZE: u32 = 4;

    /// Unique file under the temp dir; the caller removes it.
    fn temp_path(ext: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!(
            "mountain-climber-anim-{}-{nanos}.{ext}",
            std::process::id()
        ))
    }

    /// A GIF of `count` solid frames, each lasting `delay_ms`.
    fn gif_bytes(count: usize, delay_ms: u32) -> Vec<u8> {
        let mut buf = Vec::new();
        {
            let mut encoder = GifEncoder::new(&mut buf);
            encoder.set_repeat(Repeat::Infinite).expect("repeat");
            for i in 0..count {
                let shade = (i * 3) as u8;
                let img = RgbaImage::from_pixel(SIZE, SIZE, Rgba([shade, 200, 50, 255]));
                let frame =
                    Frame::from_parts(img, 0, 0, image::Delay::from_numer_denom_ms(delay_ms, 1));
                encoder.encode_frame(frame).expect("encode frame");
            }
        }
        buf
    }

    fn write_temp(ext: &str, bytes: &[u8]) -> PathBuf {
        let path = temp_path(ext);
        std::fs::write(&path, bytes).expect("write temp file");
        path
    }

    #[test]
    fn three_frame_gif_yields_bgr_frames() {
        let path = write_temp("gif", &gif_bytes(3, 40));
        let frames = load(&path).expect("animated gif");
        assert!(is_animated(&path));
        std::fs::remove_file(&path).ok();
        assert_eq!(frames.frames.len(), 3);
        assert_eq!(frames.delays_ms.len(), 3);
        for frame in &frames.frames {
            assert_eq!(frame.len(), 102 * 102 * 3);
        }
        assert!(frames.delays_ms.iter().all(|d| *d == 40));
    }

    #[test]
    fn delays_are_clamped() {
        assert_eq!(clamp_delay_ms(0, 1), MIN_DELAY_MS);
        assert_eq!(clamp_delay_ms(5_000, 1), MAX_DELAY_MS);
        assert_eq!(clamp_delay_ms(40, 1), 40);
        // A zero denominator must not panic.
        assert_eq!(clamp_delay_ms(40, 0), MIN_DELAY_MS);

        let path = write_temp("gif", &gif_bytes(2, 0));
        let frames = load(&path).expect("animated gif");
        std::fs::remove_file(&path).ok();
        assert_eq!(frames.delays_ms, vec![MIN_DELAY_MS; 2]);

        let path = write_temp("gif", &gif_bytes(2, 5_000));
        let frames = load(&path).expect("animated gif");
        std::fs::remove_file(&path).ok();
        assert_eq!(frames.delays_ms, vec![MAX_DELAY_MS; 2]);
    }

    #[test]
    fn frame_count_is_capped() {
        let path = write_temp("gif", &gif_bytes(MAX_FRAMES + 6, 40));
        let frames = load(&path).expect("animated gif");
        std::fs::remove_file(&path).ok();
        assert_eq!(frames.frames.len(), MAX_FRAMES);
        assert_eq!(frames.delays_ms.len(), MAX_FRAMES);
    }

    #[test]
    fn static_png_is_not_animated() {
        let img = RgbaImage::from_pixel(SIZE, SIZE, Rgba([10, 20, 30, 255]));
        let mut bytes = Vec::new();
        DynamicImage::ImageRgba8(img)
            .write_to(&mut std::io::Cursor::new(&mut bytes), ImageFormat::Png)
            .expect("encode png");
        let path = write_temp("png", &bytes);
        assert!(load(&path).is_none());
        assert!(!is_animated(&path));
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn missing_file_is_none() {
        let path = temp_path("gif");
        assert!(load(&path).is_none());
        assert!(!is_animated(&path));
    }
}
