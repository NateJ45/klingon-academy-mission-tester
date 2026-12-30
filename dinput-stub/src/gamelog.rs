//! Brings the game's own debug log back.
//!
//! In the released `ka.exe` 1.0.2 the two debug print functions were emptied out to
//! `return 1`, but about 2,200 calls to them, with their messages, are still in the program.
//! This points both functions at a working one, in memory only. The program file is never
//! changed, and nothing happens unless the bytes at both places are exactly as expected.
//! Lines go to the file named in `KA_TEST_DEBUG`.

use std::fs::File;
use std::io::Write;
use std::sync::Mutex;

/// `print(format, ...)`
const PRINT: usize = 0x004B_F3D0;
/// `print_level(level, format, ...)`
const PRINT_LEVEL: usize = 0x004B_F3E0;
/// `mov eax, 1` then `ret`: what an emptied function looks like.
const EMPTIED: [u8; 6] = [0xB8, 1, 0, 0, 0, 0xC3];
const MAX_BYTES: usize = 64 * 1024 * 1024;
const MAX_ARGS: usize = 14;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleA(name: *const u8) -> usize;
    fn VirtualProtect(at: usize, size: usize, protect: u32, old: *mut u32) -> i32;
    fn IsBadReadPtr(at: usize, size: usize) -> i32;
    fn GetTickCount() -> u32;
}

struct Out {
    file: File,
    written: usize,
}
static OUT: Mutex<Option<Out>> = Mutex::new(None);

fn write(level: Option<u32>, text: &str) {
    let mut guard = OUT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(out) = guard.as_mut().filter(|o| o.written < MAX_BYTES) {
        let level = level.map_or("-".into(), |l| l.to_string());
        let line = format!(
            "{} {level} {}\n",
            unsafe { GetTickCount() },
            text.trim_end()
        );
        out.written += line.len();
        let _ = out.file.write_all(line.as_bytes());
    }
}

/// Adds a line of our own to the game log.
pub fn note(text: &str) {
    write(None, text);
}

/// Reads a zero-terminated string, stopping at anything unreadable.
pub fn text_at(at: usize) -> String {
    let mut bytes = Vec::new();
    while bytes.len() < 2000 {
        let here = at + bytes.len();
        if at == 0 || unsafe { IsBadReadPtr(here, 1) } != 0 {
            return if bytes.is_empty() {
                format!("<bad text {at:#x}>")
            } else {
                lossy(&bytes)
            };
        }
        match unsafe { *(here as *const u8) } {
            0 => break,
            b => bytes.push(b),
        }
    }
    lossy(&bytes)
}

fn lossy(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| b as char).collect()
}

/// Fills in a C format. These calls never ran in the released game, so nothing in them is
/// trusted: a bad text pointer is reported in the line instead of crashing the game.
fn fill(format: &str, args: &[u32], text: &dyn Fn(usize) -> String) -> String {
    let mut out = String::new();
    let mut args = args.iter().copied();
    let mut chars = format.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        let mut spec = String::new();
        while let Some(&n) = chars.peek() {
            if n.is_ascii_digit() || "-+ #.lhI".contains(n) {
                spec.push(n);
                chars.next();
            } else {
                break;
            }
        }
        let width: String = spec
            .trim_start_matches('-')
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        let zero = width.starts_with('0');
        let width: usize = width.parse().unwrap_or(0).min(200);
        let value = match chars.next() {
            Some('%') => {
                out.push('%');
                continue;
            }
            Some(kind) => match (kind, args.next()) {
                (_, None) => "<?>".into(),
                ('d' | 'i', Some(v)) => (v as i32).to_string(),
                ('u', Some(v)) => v.to_string(),
                ('x', Some(v)) => format!("{v:x}"),
                ('X' | 'p', Some(v)) => format!("{v:X}"),
                ('c', Some(v)) => ((v as u8) as char).to_string(),
                ('s', Some(v)) => text(v as usize),
                ('e'..='g', Some(low)) => {
                    let high = args.next().unwrap_or(0);
                    f64::from_bits(u64::from(high) << 32 | u64::from(low)).to_string()
                }
                (other, Some(v)) => format!("<%{other} {v:#x}>"),
            },
            None => "%".into(),
        };
        let pad = width.saturating_sub(value.chars().count());
        if spec.starts_with('-') {
            out.push_str(&value);
            out.extend(std::iter::repeat_n(' ', pad));
        } else {
            out.extend(std::iter::repeat_n(if zero { '0' } else { ' ' }, pad));
            out.push_str(&value);
        }
    }
    out
}

/// Copies the values that follow `first` on the stack, as far as they can be read.
fn stack_args(first: usize) -> Vec<u32> {
    (0..MAX_ARGS)
        .map(|i| first + i * 4)
        .take_while(|&at| unsafe { IsBadReadPtr(at, 4) } == 0)
        .map(|at| unsafe { (at as *const u32).read_volatile() })
        .collect()
}

/// Entry points in assembly: they pass on the address of the caller's own arguments, which
/// ordinary Rust cannot promise to do.
#[unsafe(naked)]
unsafe extern "C" fn print() {
    core::arch::naked_asm!("lea eax, [esp+4]", "push eax", "call {}", "add esp, 4", "ret", sym on_print)
}
#[unsafe(naked)]
unsafe extern "C" fn print_level() {
    core::arch::naked_asm!("lea eax, [esp+4]", "push eax", "call {}", "add esp, 4", "ret", sym on_print_level)
}

unsafe extern "C" fn on_print(args: *const u32) -> i32 {
    let format = unsafe { *args } as usize;
    write(
        None,
        &fill(&text_at(format), &stack_args(args as usize + 4), &text_at),
    );
    1
}

unsafe extern "C" fn on_print_level(args: *const u32) -> i32 {
    let (level, format) = unsafe { (*args, *args.add(1) as usize) };
    write(
        Some(level),
        &fill(&text_at(format), &stack_args(args as usize + 8), &text_at),
    );
    1
}

/// Points both functions at ours. Returns what happened, for the log.
pub fn install() -> String {
    let Ok(path) = std::env::var("KA_TEST_DEBUG") else {
        return "game log: not asked for".into();
    };
    if unsafe { GetModuleHandleA(std::ptr::null()) } != 0x0040_0000 {
        return "game log: program not at its usual address, left alone".into();
    }
    for at in [PRINT, PRINT_LEVEL] {
        if unsafe { IsBadReadPtr(at, 6) } != 0 || unsafe { *(at as *const [u8; 6]) } != EMPTIED {
            return format!("game log: unexpected bytes at {at:#x}, left alone");
        }
    }
    let Ok(file) = File::create(&path) else {
        return "game log: cannot create the file, left alone".into();
    };
    *OUT.lock().unwrap_or_else(|e| e.into_inner()) = Some(Out { file, written: 0 });
    for (at, to) in [
        (PRINT, print as *const () as usize),
        (PRINT_LEVEL, print_level as *const () as usize),
    ] {
        let mut old = 0;
        unsafe {
            if VirtualProtect(at, 5, 0x40, &mut old) == 0 {
                return format!("game log: cannot change memory at {at:#x}");
            }
            (at as *mut u8).write_volatile(0xE9);
            ((at + 1) as *mut u32).write_unaligned(to.wrapping_sub(at + 5) as u32);
            VirtualProtect(at, 5, old, &mut old);
        }
    }
    "game log: on".into()
}

#[cfg(test)]
mod tests {
    use super::fill;

    fn text(_: usize) -> String {
        "k04x".into()
    }

    #[test]
    fn fills_in_the_usual_kinds() {
        assert_eq!(
            fill("load %s = %d%%", &[1, -3i32 as u32], &text),
            "load k04x = -3%"
        );
        assert_eq!(
            fill("[%04x] [%5d] [%-6s]", &[0xAB, 42, 1], &text),
            "[00ab] [   42] [k04x  ]"
        );
    }

    #[test]
    fn a_float_uses_two_values() {
        let bits = 2.5f64.to_bits();
        assert_eq!(
            fill(
                "%4.2f then %d",
                &[bits as u32, (bits >> 32) as u32, 7],
                &text
            ),
            " 2.5 then 7"
        );
    }

    #[test]
    fn missing_values_do_not_crash() {
        assert_eq!(fill("%d %s %", &[5], &text), "5 <?> %");
    }
}
