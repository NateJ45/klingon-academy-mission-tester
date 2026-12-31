//! Runs the game's clock faster, so a test spends less time waiting.
//!
//! `ka.exe` 1.0.2 asks Windows for the time through two entries in its table of imported
//! functions. This points both at a clock of ours that runs `KA_TEST_SPEED` times as fast. It
//! changes the running game only, and only when the program and both entries are as expected.
//! Speeches, delays, warps and movies all follow this clock.
//!
//! Windows counts this time from when it started, so it is a large number on a PC that has been on
//! for days. `KA_TEST_UPTIME` adds that many hours to it, to see whether the game minds.

use std::ffi::c_void;
use std::sync::Mutex;

/// Where `ka.exe` keeps the addresses of `GetTickCount` and `timeGetTime`.
const ENTRIES: [(usize, &[u8], &[u8]); 2] = [
    (0x0073_10C0, b"kernel32.dll\0", b"GetTickCount\0"),
    (0x0073_1210, b"winmm.dll\0", b"timeGetTime\0"),
];
pub const FASTEST: u32 = 16;
/// The script engine multiplies the time by 1000 in a 32-bit number and divides it again, so its
/// clock goes back to zero each time this many microseconds have passed: every 71.6 minutes.
const SCRIPT_WRAP: u64 = 1 << 32;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleA(name: *const u8) -> usize;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
    fn VirtualProtect(at: usize, size: usize, protect: u32, old: *mut u32) -> i32;
    fn IsBadReadPtr(at: usize, size: usize) -> i32;
}

/// One of the two clocks: the real function, and the moment its speed last changed.
struct Clock {
    real: usize,
    real_then: u32,
    ours_then: u32,
    speed: u32,
}

impl Clock {
    /// Our time for a real time. Both wrap around after 49 days, as the real ones do.
    fn at(&self, real: u32) -> u32 {
        self.ours_then
            .wrapping_add(real.wrapping_sub(self.real_then).wrapping_mul(self.speed))
    }

    /// Changes the speed without a jump, so time never runs backwards.
    fn set_speed(&mut self, real: u32, speed: u32) {
        self.ours_then = self.at(real);
        self.real_then = real;
        self.speed = speed;
    }

    /// Moves our time on by whole hours, as if Windows had been on for longer.
    fn add_hours(&mut self, hours: u32) {
        self.ours_then = self.ours_then.wrapping_add(hours.wrapping_mul(3_600_000));
    }
}

static CLOCKS: Mutex<Vec<Clock>> = Mutex::new(Vec::new());

fn read(real: usize) -> u32 {
    let real: unsafe extern "system" fn() -> u32 = unsafe { std::mem::transmute(real) };
    unsafe { real() }
}

fn now(which: usize) -> u32 {
    let clocks = CLOCKS.lock().unwrap_or_else(|e| e.into_inner());
    clocks.get(which).map_or(0, |c| c.at(read(c.real)))
}
unsafe extern "system" fn tick_count() -> u32 {
    now(0)
}
unsafe extern "system" fn time_get_time() -> u32 {
    now(1)
}

/// Sets how many times faster than real time the game runs. Returns what happened, for the log.
pub fn set_speed(speed: u32) -> String {
    let speed = speed.clamp(1, FASTEST);
    let mut clocks = CLOCKS.lock().unwrap_or_else(|e| e.into_inner());
    if clocks.is_empty() {
        let mut found = Vec::new();
        for (entry, module, name) in ENTRIES {
            let real = unsafe {
                GetProcAddress(
                    GetModuleHandleA(module.as_ptr()) as *mut c_void,
                    name.as_ptr(),
                )
            } as usize;
            let same = unsafe { IsBadReadPtr(entry, 4) == 0 && *(entry as *const usize) == real };
            if real == 0 || !same {
                return format!("CLOCK unexpected entry at {entry:#x}, left alone");
            }
            let then = read(real);
            found.push(Clock {
                real,
                real_then: then,
                ours_then: then,
                speed: 1,
            });
        }
        *clocks = found;
        let ours = [
            tick_count as *const () as usize,
            time_get_time as *const () as usize,
        ];
        for ((entry, ..), ours) in ENTRIES.iter().zip(ours) {
            let mut old = 0;
            unsafe {
                if VirtualProtect(*entry, 4, 0x04, &mut old) == 0 {
                    return format!("CLOCK cannot change memory at {entry:#x}");
                }
                (*entry as *mut usize).write_volatile(ours);
                VirtualProtect(*entry, 4, old, &mut old);
            }
        }
    }
    for c in clocks.iter_mut() {
        let real = read(c.real);
        c.set_speed(real, speed);
    }
    format!("CLOCK runs at {speed} times normal speed")
}

/// How far to move `now` on so the script engine's clock goes back to zero in `secs` seconds.
fn until_wrap(now: u32, secs: u32) -> u32 {
    let left = (SCRIPT_WRAP - u64::from(now) * 1000 % SCRIPT_WRAP).div_ceil(1000) as u32;
    let want = secs * 1000;
    if left >= want {
        left - want
    } else {
        left + (SCRIPT_WRAP / 1000) as u32 - want
    }
}

/// Reads `KA_TEST_SPEED`, `KA_TEST_UPTIME` (hours) and `KA_TEST_WRAP` (seconds until the script
/// engine's clock goes back to zero). Without them the clock is left alone.
pub fn install() -> Option<String> {
    let number = |name| std::env::var(name).ok()?.parse::<u32>().ok();
    let speed = number("KA_TEST_SPEED").unwrap_or(1);
    let hours = number("KA_TEST_UPTIME").unwrap_or(0);
    let wrap = number("KA_TEST_WRAP").unwrap_or(0).min(4000);
    if speed <= 1 && hours == 0 && wrap == 0 {
        return None;
    }
    let result = set_speed(speed);
    let mut clocks = CLOCKS.lock().unwrap_or_else(|e| e.into_inner());
    if (hours == 0 && wrap == 0) || clocks.is_empty() {
        return Some(result);
    }
    clocks.iter_mut().for_each(|c| c.add_hours(hours));
    if wrap > 0 {
        for c in clocks.iter_mut() {
            let on = until_wrap(c.at(read(c.real)), wrap);
            c.ours_then = c.ours_then.wrapping_add(on);
        }
    }
    Some(format!(
        "{result}, {hours} hours added, script clock back to zero in {wrap} s (0: not moved)"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_of_speed_never_jumps() {
        let mut c = Clock {
            real: 0,
            real_then: 1000,
            ours_then: 1000,
            speed: 1,
        };
        assert_eq!(c.at(1500), 1500);
        c.set_speed(2000, 4);
        assert_eq!((c.at(2000), c.at(2010)), (2000, 2040));
        c.set_speed(3000, 1);
        assert_eq!((c.at(3000), c.at(3001)), (6000, 6001));
    }

    #[test]
    fn the_clock_can_wrap_around() {
        let c = Clock {
            real: 0,
            real_then: u32::MAX - 9,
            ours_then: u32::MAX - 9,
            speed: 2,
        };
        assert_eq!(c.at(0), 10);
    }

    #[test]
    fn the_script_clock_wraps_when_asked() {
        let script = |ms: u32| ms.wrapping_mul(1000) / 1000;
        for now in [0, 5_000, 4_290_000, 38_000_000, 400_000_000] {
            let then = now + until_wrap(now, 90) + 90_000;
            assert!(script(then - 2) > 4_290_000, "{now}");
            assert!(script(then + 1) < 5, "{now}");
        }
    }

    #[test]
    fn hours_can_be_added() {
        let mut c = Clock {
            real: 0,
            real_then: 1000,
            ours_then: 1000,
            speed: 1,
        };
        c.add_hours(100);
        assert_eq!(c.at(1500), 360_001_500);
        c.set_speed(2000, 2);
        assert_eq!(c.at(2010), 360_002_020);
    }

    #[test]
    fn another_program_is_left_alone() {
        assert!(set_speed(4).contains("left alone"));
    }
}
