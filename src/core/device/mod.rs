//! Everything that touches the device. One thread owns it, the UI talks to it
//! through channels: open/claim races make the pad re-enumerate, so there must
//! only ever be one owner.

use std::collections::HashSet;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use nusb::transfer::{Buffer, Completion, Interrupt, Out};
use nusb::MaybeFuture;

use crate::core::anim::Frames;
use crate::core::render::KeyVisual;

pub mod hidraw;
pub mod protocol;
pub mod usbreset;
use protocol as p;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Disconnected,
    /// The pad is there but its command interface is missing: we are resetting
    /// it over USB instead of asking for the cable.
    Resetting,
    Ready,
    Error(String),
}

#[derive(Debug, Clone)]
pub enum Event {
    Status(Status),
    Key(u8),
    /// One key finished uploading, for the per-key progress in the UI.
    Uploaded(u8),
    /// The whole batch landed: no more "sending…" on the keys.
    UploadsDone,
}

#[derive(Debug)]
enum Request {
    Show(Vec<(u8, KeyVisual)>),
    ShowOne(u8, KeyVisual),
    Brightness(u8),
    /// Drop the session and let the reconnect path reset the device.
    Reset,
    Stop,
}

/// One animated key currently playing.
struct Playing {
    frames: Vec<Vec<u8>>,
    delays_ms: Vec<u16>,
    index: usize,
    due: Instant,
}

impl Playing {
    fn from_frames(frames: Frames, now: Instant) -> Self {
        let delay = frames.delays_ms.first().copied().unwrap_or(80).max(20);
        Self {
            frames: frames.frames,
            delays_ms: frames.delays_ms,
            index: 0,
            due: now + Duration::from_millis(u64::from(delay)),
        }
    }

    /// Advance and return the frame that should be on screen now.
    fn tick(&mut self, now: Instant) -> Option<&Vec<u8>> {
        if now < self.due {
            return None;
        }
        self.index = (self.index + 1) % self.frames.len();
        let delay = self
            .delays_ms
            .get(self.index)
            .copied()
            .unwrap_or(80)
            .max(20);
        self.due = now + Duration::from_millis(u64::from(delay));
        self.frames.get(self.index)
    }
}

fn animations_of(images: &[(u8, KeyVisual)]) -> std::collections::HashMap<u8, Playing> {
    let now = Instant::now();
    images
        .iter()
        .filter_map(|(key, visual)| match visual {
            KeyVisual::Animated(frames) => Some((*key, Playing::from_frames(frames.clone(), now))),
            KeyVisual::Still(_) => None,
        })
        .collect()
}

/// Handle to the device thread.
pub struct Pad {
    requests: Sender<Request>,
    events: Receiver<Event>,
}

impl Pad {
    pub fn spawn() -> Self {
        let (requests, request_rx) = mpsc::channel();
        let (event_tx, events) = mpsc::channel();
        thread::Builder::new()
            .name("mountain-climber-device".into())
            .spawn(move || worker(request_rx, event_tx))
            .expect("spawn device thread");
        Self { requests, events }
    }

    /// Drain with `try_recv` from the UI thread.
    pub fn events(&self) -> &Receiver<Event> {
        &self.events
    }

    /// Push a full set of key images. Kept by the device thread and re-sent
    /// after a reconnect, because the pad's framebuffers are RAM.
    pub fn show(&self, images: Vec<(u8, KeyVisual)>) {
        let _ = self.requests.send(Request::Show(images));
    }

    /// Replace one key, keeping the rest of the cached set intact.
    pub fn show_one(&self, key: u8, visual: KeyVisual) {
        let _ = self.requests.send(Request::ShowOne(key, visual));
    }

    pub fn brightness(&self, percent: u8) {
        let _ = self.requests.send(Request::Brightness(percent));
    }

    pub fn stop(&self) {
        let _ = self.requests.send(Request::Stop);
    }

    /// Software replug, used by the GUI when the pad is stuck.
    pub fn reset(&self) {
        let _ = self.requests.send(Request::Reset);
    }
}

#[cfg(debug_assertions)]
static FAKE_MISSING: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn worker(requests: Receiver<Request>, events: Sender<Event>) {
    let mut images: Vec<(u8, KeyVisual)> = Vec::new();
    let mut playing: std::collections::HashMap<u8, Playing> = std::collections::HashMap::new();
    let mut brightness: Option<u8> = None;
    let mut announced = Status::Disconnected;
    // Software replug bookkeeping: a few tries, spaced out, then stop.
    let mut reset_attempts: u8 = 0;
    let mut last_reset = Instant::now()
        .checked_sub(usbreset::MIN_INTERVAL)
        .unwrap_or_else(Instant::now);

    loop {
        let conn = match Conn::open(&events) {
            Ok(conn) => {
                reset_attempts = 0;
                conn
            }
            Err(err) => {
                // The pad is on the bus but its command interface is gone: that
                // is exactly the state where the cable used to be the only way
                // out, so reset it over USB and try again.
                let interface_missing = err.contains("not plugged in");
                if interface_missing
                    && usbreset::find().is_some()
                    && usbreset::should_reset(reset_attempts, last_reset.elapsed())
                {
                    reset_attempts += 1;
                    last_reset = Instant::now();
                    let _ = events.send(Event::Status(Status::Resetting));
                    if let Err(reset_err) = usbreset::reset() {
                        let _ = events.send(Event::Status(Status::Error(reset_err)));
                    }
                    // The device comes back with a new address; give it a beat.
                    thread::sleep(Duration::from_millis(1500));
                    continue;
                }
                let message = if interface_missing && reset_attempts >= usbreset::MAX_ATTEMPTS {
                    format!("{err} - reset software tentato {reset_attempts} volte: scollega e ricollega il pad")
                } else {
                    err
                };
                if announced != Status::Error(message.clone()) {
                    announced = Status::Error(message);
                    let _ = events.send(Event::Status(announced.clone()));
                }
                match requests.recv_timeout(Duration::from_secs(1)) {
                    Ok(Request::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                    Ok(Request::Show(set)) => {
                        images = set;
                        playing = animations_of(&images);
                    }
                    Ok(Request::ShowOne(key, visual)) => {
                        images.retain(|(index, _)| *index != key);
                        images.push((key, visual));
                        playing = animations_of(&images);
                    }
                    Ok(Request::Brightness(value)) => brightness = Some(value),
                    Ok(Request::Reset) => {
                        let _ = usbreset::reset();
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                }
                continue;
            }
        };

        announced = Status::Ready;
        let _ = events.send(Event::Status(announced.clone()));
        let mut conn = conn;

        if let Some(value) = brightness {
            let _ = conn.set_brightness(value, &events);
        }
        if !images.is_empty() {
            push_all(&mut conn, &images, &events);
        }

        loop {
            if let Err(err) = conn.pump(&events) {
                announced = Status::Error(err);
                let _ = events.send(Event::Status(announced.clone()));
                break;
            }
            // Animation comes first: the pad has no timer of its own, every
            // frame is a full upload.
            let now = Instant::now();
            let due: Vec<u8> = playing
                .iter()
                .filter(|(_, animation)| now >= animation.due)
                .map(|(key, _)| *key)
                .collect();
            if let Some(key) = due.first().copied() {
                if let Some(frame) = playing.get_mut(&key).and_then(|a| a.tick(now)).cloned() {
                    // No progress event here: a looping icon would leave the
                    // "sending…" badge on forever.
                    if conn.write_image(key, &frame, &events).is_err() {
                        playing.remove(&key);
                    }
                }
            }

            match requests.recv_timeout(Duration::from_millis(20)) {
                Ok(Request::Stop) => return,
                Ok(Request::Show(set)) => {
                    images = set;
                    playing = animations_of(&images);
                    push_all(&mut conn, &images, &events);
                }
                Ok(Request::ShowOne(key, visual)) => {
                    images.retain(|(index, _)| *index != key);
                    let first = visual.first_frame().to_vec();
                    images.push((key, visual));
                    playing = animations_of(&images);
                    if let Err(err) = conn.write_image(key, &first, &events) {
                        let _ = events.send(Event::Status(Status::Error(err)));
                    } else {
                        let _ = events.send(Event::UploadsDone);
                    }
                }
                Ok(Request::Brightness(value)) => {
                    brightness = Some(value);
                    let _ = conn.set_brightness(value, &events);
                }
                Ok(Request::Reset) => {
                    // Dropping the session makes the reconnect path reset.
                    let _ = usbreset::reset();
                    break;
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }

        thread::sleep(Duration::from_millis(500));
    }
}

fn push_all(conn: &mut Conn, images: &[(u8, KeyVisual)], events: &Sender<Event>) {
    for (key, visual) in images {
        match conn.write_image(*key, visual.first_frame(), events) {
            Ok(()) => {
                let _ = events.send(Event::Uploaded(*key));
            }
            Err(err) => {
                let _ = events.send(Event::Status(Status::Error(err)));
                return;
            }
        }
    }
    let _ = events.send(Event::UploadsDone);
}

struct Conn {
    writer: File,
    reports: Receiver<Vec<u8>>,
    alive: Arc<AtomicBool>,
    pixels: nusb::Interface,
    held: HashSet<u8>,
}

impl Conn {
    fn open(events: &Sender<Event>) -> Result<Self, String> {
        // Diagnostic for the recovery path: pretend the command interface is
        // missing for the next N opens (`=2`) or forever (`=always`), and watch
        // the app reset the pad by itself. Debug builds only.
        #[cfg(debug_assertions)]
        if std::env::var("MOUNTAIN_CLIMBER_FAKE_NO_IF3").is_ok_and(|value| {
            let done = FAKE_MISSING.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            match value.parse::<u32>() {
                Ok(limit) => done < limit,
                Err(_) => true,
            }
        }) {
            return Err("DisplayPad not plugged in".into());
        }

        let node: PathBuf = hidraw::command_node().ok_or("DisplayPad not plugged in")?;
        let reader = File::open(&node).map_err(|e| open_hint(&node, e))?;
        let writer = OpenOptions::new()
            .write(true)
            .open(&node)
            .map_err(|e| open_hint(&node, e))?;

        let (tx, reports) = mpsc::channel();
        let alive = Arc::new(AtomicBool::new(true));
        {
            let alive = Arc::clone(&alive);
            thread::Builder::new()
                .name("mountain-climber-reader".into())
                .spawn(move || {
                    let mut buf = [0u8; 64];
                    loop {
                        match (&reader).read(&mut buf) {
                            Ok(0) => thread::sleep(Duration::from_millis(10)),
                            Ok(n) => {
                                if tx.send(buf[..n].to_vec()).is_err() {
                                    break;
                                }
                            }
                            Err(_) => {
                                alive.store(false, Ordering::Relaxed);
                                break;
                            }
                        }
                    }
                })
                .map_err(|e| e.to_string())?;
        }

        let pixels = open_pixels()?;
        arm_keys();

        let mut conn = Self {
            writer,
            reports,
            alive,
            pixels,
            held: HashSet::new(),
        };
        conn.handshake(events)?;
        Ok(conn)
    }

    fn handshake(&mut self, events: &Sender<Event>) -> Result<(), String> {
        for _ in 0..20 {
            self.writer
                .write_all(&p::INIT_MSG[1..])
                .map_err(|e| format!("init write: {e}"))?;
            if self.wait_for(&p::INIT_MSG[1..6], Duration::from_millis(500), events) {
                // The display engine is not ready right after the ack.
                thread::sleep(Duration::from_millis(250));
                return Ok(());
            }
        }
        Err("DisplayPad did not answer INIT".into())
    }

    /// Read reports until one starts with `prefix`, forwarding key presses.
    /// Returns false on timeout instead of failing: INIT is retried.
    fn wait_for(&mut self, prefix: &[u8], timeout: Duration, events: &Sender<Event>) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            match self.reports.recv_timeout(left) {
                Ok(report) => {
                    if report.starts_with(prefix) {
                        return true;
                    }
                    self.handle_report(&report, events);
                }
                Err(_) => return false,
            }
        }
    }

    /// Forward anything the pad sent while idle, and notice a dead reader.
    fn pump(&mut self, events: &Sender<Event>) -> Result<(), String> {
        while let Ok(report) = self.reports.try_recv() {
            self.handle_report(&report, events);
        }
        if !self.alive.load(Ordering::Relaxed) {
            return Err("DisplayPad disconnected".into());
        }
        Ok(())
    }

    fn handle_report(&mut self, report: &[u8], events: &Sender<Event>) {
        if report.first() != Some(&0x01) {
            return;
        }
        let current: HashSet<u8> = p::decode(report).into_iter().collect();
        for key in current.difference(&self.held).copied() {
            let _ = events.send(Event::Key(key));
        }
        self.held = current;
    }

    fn write_image(&mut self, key: u8, bgr: &[u8], events: &Sender<Event>) -> Result<(), String> {
        let started = Instant::now();
        // MOUNTAIN_CLIMBER_TRACE=1 makes every upload visible; the only way to see
        // the animation loop from outside.
        let trace = std::env::var_os("MOUNTAIN_CLIMBER_TRACE").is_some();
        self.writer
            .write_all(&p::image_command(key))
            .map_err(|e| format!("key {key} command: {e}"))?;
        if !self.wait_for(&[0x21, 0x00, 0x00], Duration::from_secs(2), events) {
            return Err(format!("key {key}: pad never asked for pixels"));
        }

        let payload = p::image_payload(bgr);
        let mut endpoint = self
            .pixels
            .endpoint::<Interrupt, Out>(p::EP_DISPLAY)
            .map_err(|e| format!("display endpoint: {e}"))?;
        for chunk in payload.chunks(p::CHUNK) {
            let completion: Completion =
                endpoint.transfer_blocking(Buffer::from(chunk.to_vec()), Duration::from_secs(2));
            if let Some(err) = completion.status.err() {
                return Err(format!("key {key} stream: {err:?}"));
            }
        }
        if !self.wait_for(&[0x21, 0x00, 0xFF], Duration::from_secs(3), events) {
            return Err(format!("key {key}: transfer not confirmed"));
        }
        if trace {
            eprintln!("upload key {key} in {:?}", started.elapsed());
        }
        Ok(())
    }

    fn set_brightness(&mut self, percent: u8, events: &Sender<Event>) -> Result<(), String> {
        let buf = protocol::brightness_command(percent);
        self.writer
            .write_all(&buf)
            .map_err(|e| format!("brightness: {e}"))?;
        // The pad echoes the command once it has applied it. Waiting for that
        // echo also keeps it out of the next handshake, which would otherwise
        // read it as a stray reply.
        let echoed = self.wait_for(&[0x12, 0x03], Duration::from_millis(800), events);
        if std::env::var_os("MOUNTAIN_CLIMBER_TRACE").is_some() {
            eprintln!("brightness {percent}% echo={echoed}");
        }
        Ok(())
    }
}

fn open_hint(node: &std::path::Path, err: std::io::Error) -> String {
    if err.kind() == std::io::ErrorKind::PermissionDenied {
        format!(
            "no permission on {} - install the udev rule (see README)",
            node.display()
        )
    } else {
        format!("open {}: {err}", node.display())
    }
}

fn open_pixels() -> Result<nusb::Interface, String> {
    let info = nusb::list_devices()
        .wait()
        .map_err(|e| format!("usb enumeration: {e}"))?
        .find(|d| d.vendor_id() == p::VID && d.product_id() == p::PID)
        .ok_or("DisplayPad not visible on the USB bus")?;
    let device = info.open().wait().map_err(|e| format!("usb open: {e}"))?;
    device
        .claim_interface(p::IF_PIXELS)
        .wait()
        .map_err(|e| format!("claim display interface: {e}"))
}

/// IF0 has no OUT endpoint, so writing report 3 to its hidraw node becomes the
/// SET_REPORT control transfer the pad needs before it reports keys.
fn arm_keys() {
    let Some(node) = hidraw::keyboard_node() else {
        return;
    };
    if let Ok(mut file) = OpenOptions::new().write(true).open(node) {
        let _ = file.write_all(&p::KEY_REPORT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::anim::Frames;

    fn frames() -> Frames {
        Frames {
            frames: vec![vec![1, 1, 1], vec![2, 2, 2]],
            delays_ms: vec![50, 50],
        }
    }

    #[test]
    fn animation_only_advances_when_its_delay_is_due() {
        let now = Instant::now();
        let mut playing = Playing::from_frames(frames(), now);
        assert_eq!(playing.tick(now), None, "the first frame is already shown");
        let later = now + Duration::from_millis(60);
        assert_eq!(playing.tick(later), Some(&vec![2, 2, 2]));
        // Loops back to the first frame after the second delay.
        let later = later + Duration::from_millis(60);
        assert_eq!(playing.tick(later), Some(&vec![1, 1, 1]));
    }

    #[test]
    fn zero_delays_are_clamped_so_the_pad_is_not_flooded() {
        let now = Instant::now();
        let playing = Playing::from_frames(
            Frames {
                frames: vec![vec![0; 3]],
                delays_ms: vec![0],
            },
            now,
        );
        assert!(playing.due >= now + Duration::from_millis(20));
    }

    #[test]
    fn only_animated_visuals_start_playing() {
        let images = vec![
            (0, KeyVisual::Still(vec![0; 3])),
            (3, KeyVisual::Animated(frames())),
        ];
        let playing = animations_of(&images);
        assert_eq!(playing.len(), 1);
        assert!(playing.contains_key(&3));
    }
}
