//! Writes a short crash record when the game hits an error it does not handle.
//!
//! The record goes to the file named in `KA_TEST_CRASH`: what went wrong, where in which
//! file, the registers, and the likely chain of calls. It holds program addresses only, no
//! names of people, folders or the computer.

use std::fmt::Write as _;

type Ptr = *mut std::ffi::c_void;

#[repr(C)]
struct Record {
    code: u32,
    flags: u32,
    next: *const Record,
    address: usize,
    count: u32,
    info: [usize; 15],
}
#[repr(C)]
struct Pointers {
    record: *const Record,
    context: *const u8,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetUnhandledExceptionFilter(f: unsafe extern "system" fn(*const Pointers) -> i32) -> Ptr;
    fn GetModuleHandleExA(flags: u32, at: usize, out: *mut usize) -> i32;
    fn GetModuleFileNameA(module: usize, out: *mut u8, size: u32) -> u32;
    fn IsBadReadPtr(at: usize, size: usize) -> i32;
}

/// Offsets of the registers we want inside the 32-bit Windows CONTEXT structure.
const REGISTERS: [(&str, usize); 9] = [
    ("edi", 0x9C),
    ("esi", 0xA0),
    ("ebx", 0xA4),
    ("edx", 0xA8),
    ("ecx", 0xAC),
    ("eax", 0xB0),
    ("ebp", 0xB4),
    ("eip", 0xB8),
    ("esp", 0xC4),
];

/// `ka.exe+0x1234`: the file name only, never the folder, which can hold a person's name.
pub fn place(at: usize) -> Option<String> {
    let mut module = 0;
    let mut path = [0u8; 520];
    unsafe {
        if GetModuleHandleExA(4 | 2, at, &mut module) == 0 {
            return None;
        }
        let n = GetModuleFileNameA(module, path.as_mut_ptr(), 520) as usize;
        let path = String::from_utf8_lossy(&path[..n]).into_owned();
        Some(format!("{}+{:#x}", file_name(&path), at - module))
    }
}

fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

unsafe fn describe(p: &Pointers) -> String {
    let r = unsafe { &*p.record };
    let mut out = format!("code {:#010x}\n", r.code);
    let _ = writeln!(
        out,
        "at {:#010x} {}",
        r.address,
        place(r.address).unwrap_or("(no file)".into())
    );
    if r.code == 0xC000_0005 && r.count >= 2 {
        let what = ["reading", "writing"].get(r.info[0]).unwrap_or(&"running");
        let _ = writeln!(out, "{what} {:#010x}", r.info[1]);
    }
    let mut esp = 0;
    for (name, offset) in REGISTERS {
        let v = unsafe { (p.context.add(offset) as *const u32).read_unaligned() };
        if name == "esp" {
            esp = v as usize;
        }
        let _ = write!(out, "{name}={v:08x} ");
    }
    out.push_str("\nlikely calls, newest first:\n");
    // The game keeps no frame pointers, so list values on the stack that point just after a call.
    let mut found = 0;
    for i in 0..1500 {
        let at = esp + i * 4;
        if found >= 30 || unsafe { IsBadReadPtr(at, 4) } != 0 {
            break;
        }
        let v = unsafe { *(at as *const u32) } as usize;
        if v < 0x1_0000 || unsafe { IsBadReadPtr(v.wrapping_sub(7), 7) } != 0 {
            continue;
        }
        if after_call(unsafe { &*(v.wrapping_sub(7) as *const [u8; 7]) })
            && let Some(place) = place(v)
        {
            let _ = writeln!(out, "  {v:#010x} {place}");
            found += 1;
        }
    }
    out
}

/// Whether the 7 bytes before an address end in a call instruction.
fn after_call(b: &[u8; 7]) -> bool {
    let reg2 = |m: u8| m >> 3 & 7 == 2;
    b[2] == 0xE8
        || (b[1] == 0xFF && b[2] == 0x15)
        || (b[5] == 0xFF && reg2(b[6]))
        || (b[4] == 0xFF && reg2(b[5]) && b[5] >> 6 == 1)
}

unsafe extern "system" fn on_crash(p: *const Pointers) -> i32 {
    if let Ok(path) = std::env::var("KA_TEST_CRASH") {
        let _ = std::fs::write(path, unsafe { describe(&*p) });
    }
    1 // end the program without a Windows error box, which would hang an unattended run
}

pub fn install() {
    if std::env::var_os("KA_TEST_CRASH").is_some() {
        unsafe { SetUnhandledExceptionFilter(on_crash) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_names_are_left_out() {
        assert_eq!(file_name(r"C:\Users\someone\Games\ka.exe"), "ka.exe");
        let here = place(folder_names_are_left_out as *const () as usize).unwrap();
        assert!(!here.contains('\\') && here.contains(".exe+0x"));
    }

    #[test]
    fn knows_a_call_when_it_sees_one() {
        assert!(after_call(&[0, 0, 0xE8, 1, 2, 3, 4]));
        assert!(after_call(&[0, 0xFF, 0x15, 1, 2, 3, 4]));
        assert!(after_call(&[0, 0, 0, 0, 0, 0xFF, 0xD0]));
        assert!(!after_call(&[0x90; 7]));
    }
}
