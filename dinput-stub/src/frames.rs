//! Counts the game's frames, and can hold them to a chosen rate.
//!
//! The main loop of `ka.exe` 1.0.2 makes one call that runs exactly once per frame, after it has
//! worked out how long the last frame took. This puts a counter in front of that call. With
//! `KA_TEST_FPS` it also waits there, so the same mission can be tried at several frame rates.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// The call in the main loop, and the function it calls.
const CALL: usize = 0x004D_9958;
const TARGET: usize = 0x0065_EB60;
/// Where the game keeps the length of the last frame, in whole milliseconds.
const LENGTH: usize = 0x009A_6CD8;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn VirtualProtect(at: usize, size: usize, protect: u32, old: *mut u32) -> i32;
    fn IsBadReadPtr(at: usize, size: usize) -> i32;
}
#[link(name = "winmm")]
unsafe extern "system" {
    fn timeBeginPeriod(ms: u32) -> u32;
}

static LIMIT: AtomicU32 = AtomicU32::new(0);
static SEEN: Mutex<Seen> = Mutex::new(Seen::new());
static LAST: Mutex<Option<Instant>> = Mutex::new(None);

/// The frames since the last report.
struct Seen {
    frames: u32,
    shortest: u32,
    longest: u32,
}
impl Seen {
    const fn new() -> Self {
        Self {
            frames: 0,
            shortest: u32::MAX,
            longest: 0,
        }
    }
    fn add(&mut self, ms: u32) {
        self.frames += 1;
        self.shortest = self.shortest.min(ms);
        self.longest = self.longest.max(ms);
    }
    fn report(&self, secs: f32) -> Option<String> {
        (self.frames > 0).then(|| {
            format!(
                "FRAMES {:.0} per second, {} to {} ms each",
                self.frames as f32 / secs,
                self.shortest,
                self.longest
            )
        })
    }
}

/// Waits until a frame has lasted long enough for `fps`. Sleeps first, then watches the clock,
/// because a sleep alone is only good to about a millisecond.
fn hold(last: Option<Instant>, fps: u32) -> Instant {
    if let (Some(last), true) = (last, fps > 0) {
        let until = last + Duration::from_secs_f64(1.0 / f64::from(fps));
        let left = until.saturating_duration_since(Instant::now());
        if left > Duration::from_millis(3) {
            std::thread::sleep(left - Duration::from_millis(2));
        }
        while Instant::now() < until {
            std::hint::spin_loop();
        }
    }
    Instant::now()
}

unsafe extern "C" fn on_frame() -> usize {
    let ms = unsafe { (LENGTH as *const u32).read_volatile() };
    SEEN.lock().unwrap_or_else(|e| e.into_inner()).add(ms);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    *last = Some(hold(*last, LIMIT.load(Ordering::Relaxed)));
    drop(last);
    let real: unsafe extern "C" fn() -> usize = unsafe { std::mem::transmute(TARGET) };
    let ship = unsafe { real() };
    if let Some(at) = position(ship) {
        let mut flight = FLIGHT.lock().unwrap_or_else(|e| e.into_inner());
        if flight.worth_noting(at) {
            crate::gamelog::note(&format!("AT {:.0} {:.0} {:.0}", at[0], at[1], at[2]));
        }
    }
    ship
}

static FLIGHT: Mutex<Flight> = Mutex::new(Flight { last: None });

/// Where the player's ship was last noted. Only a ship at warp gets far enough to be noted often.
struct Flight {
    last: Option<([f32; 3], Instant)>,
}
impl Flight {
    fn worth_noting(&mut self, at: [f32; 3]) -> bool {
        let now = Instant::now();
        if let Some((from, then)) = self.last {
            let far = at.iter().zip(from).any(|(a, b)| (a - b).abs() > 1_000.0);
            if !far || now - then < Duration::from_millis(250) {
                return false;
            }
        }
        self.last = Some((at, now));
        true
    }
}

/// The position of the ship the main loop's call returned.
fn position(ship: usize) -> Option<[f32; 3]> {
    if ship == 0 || unsafe { IsBadReadPtr(ship + 0x104, 4) } != 0 {
        return None;
    }
    let body = unsafe { ((ship + 0x104) as *const usize).read() };
    if body == 0 || unsafe { IsBadReadPtr(body + 0xDC, 12) } != 0 {
        return None;
    }
    Some(unsafe { ((body + 0xDC) as *const [f32; 3]).read() })
}

/// The five bytes of a call at `from` to `to`.
fn call(from: usize, to: usize) -> [u8; 5] {
    let mut bytes = [0xE8; 5];
    let far = (to as u32).wrapping_sub(from as u32).wrapping_sub(5);
    bytes[1..].copy_from_slice(&far.to_le_bytes());
    bytes
}

/// Sets the highest frame rate, or 0 for no limit.
pub fn set_limit(fps: u32) -> String {
    LIMIT.store(fps, Ordering::Relaxed);
    match fps {
        0 => "FRAMES not held back".into(),
        n => format!("FRAMES held to {n} per second"),
    }
}

/// Starts counting, and reads `KA_TEST_FPS`. Another version of the game is left alone.
pub fn install() -> String {
    let at = CALL as *mut [u8; 5];
    if unsafe { IsBadReadPtr(CALL, 5) } != 0 || unsafe { at.read() } != call(CALL, TARGET) {
        return format!("FRAMES unexpected code at {CALL:#x}, left alone");
    }
    let mut old = 0;
    unsafe {
        timeBeginPeriod(1);
        if VirtualProtect(CALL, 5, 0x40, &mut old) == 0 {
            return format!("FRAMES cannot change memory at {CALL:#x}");
        }
        at.write(call(CALL, on_frame as *const () as usize));
        VirtualProtect(CALL, 5, old, &mut old);
    }
    let fps = std::env::var("KA_TEST_FPS").ok();
    set_limit(fps.and_then(|f| f.parse().ok()).unwrap_or(0))
}

/// Writes the frame rate to the log every five seconds.
pub fn watch(log: fn(&str)) {
    std::thread::spawn(move || {
        loop {
            let then = Instant::now();
            std::thread::sleep(Duration::from_secs(5));
            let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
            let seen = std::mem::replace(&mut *seen, Seen::new());
            if let Some(line) = seen.report(then.elapsed().as_secs_f32()) {
                log(&line);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_points_at_its_target() {
        assert_eq!(call(0x1000, 0x1005), [0xE8, 0, 0, 0, 0]);
        assert_eq!(call(0x1000, 0x0F05), [0xE8, 0x00, 0xFF, 0xFF, 0xFF]);
    }

    #[test]
    fn reports_the_rate_and_the_spread() {
        let mut s = Seen::new();
        assert_eq!(s.report(5.0), None);
        for ms in [4, 5, 33] {
            s.add(ms);
        }
        assert_eq!(
            s.report(1.0).unwrap(),
            "FRAMES 3 per second, 4 to 33 ms each"
        );
    }

    #[test]
    fn holds_a_frame_back() {
        let start = Instant::now();
        hold(Some(start), 50);
        assert!(start.elapsed() >= Duration::from_millis(20));
        let start = Instant::now();
        hold(Some(start), 0);
        assert!(start.elapsed() < Duration::from_millis(20));
    }

    #[test]
    fn another_program_is_left_alone() {
        assert!(install().contains("left alone"));
    }
}
