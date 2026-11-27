//! Animated icon previews. Decoding happens once per file and is cached; the
//! frame shown is picked from a millisecond clock the shell ticks forward.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use iced::widget::image;

use crate::core::anim;

struct Clip {
    frames: Vec<image::Handle>,
    /// Absolute start of every frame in the loop, in milliseconds.
    starts: Vec<u64>,
    total: u64,
}

type Cache = Mutex<HashMap<String, Option<Arc<Clip>>>>;

fn cache() -> &'static Cache {
    static CACHE: OnceLock<Cache> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn clip(path: &Path) -> Option<Arc<Clip>> {
    let key = path.to_string_lossy().into_owned();
    if let Some(cached) = cache().lock().ok()?.get(&key) {
        return cached.clone();
    }

    let loaded = anim::load(path).map(|frames| {
        let mut starts = Vec::with_capacity(frames.frames.len());
        let mut at = 0u64;
        for delay in &frames.delays_ms {
            starts.push(at);
            at += u64::from(*delay);
        }
        Arc::new(Clip {
            frames: frames
                .frames
                .iter()
                .map(|bgr| image::Handle::from_rgba(anim::SIZE, anim::SIZE, rgba(bgr)))
                .collect(),
            starts,
            total: at.max(1),
        })
    });

    cache().lock().ok()?.insert(key, loaded.clone());
    loaded
}

fn rgba(bgr: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bgr.len() / 3 * 4);
    for pixel in bgr.chunks_exact(3) {
        out.extend_from_slice(&[pixel[2], pixel[1], pixel[0], 255]);
    }
    out
}

pub fn frame_count(path: &Path) -> usize {
    clip(path).map(|clip| clip.frames.len()).unwrap_or(0)
}

/// The frame that should be visible at `elapsed_ms`.
pub fn frame(path: &Path, elapsed_ms: u64) -> Option<image::Handle> {
    let clip = clip(path)?;
    let at = elapsed_ms % clip.total;
    let index = clip
        .starts
        .iter()
        .rposition(|start| *start <= at)
        .unwrap_or(0);
    clip.frames.get(index).cloned()
}
