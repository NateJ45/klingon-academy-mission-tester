//! Playing by hand: passes the game on to Windows' own `dinput.dll`, and watches for hotkeys.

use crate::{Hr, OK, Ptr, gamelog, log, tools};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetSystemDirectoryA(out: *mut u8, size: u32) -> u32;
    fn LoadLibraryA(name: *const u8) -> Ptr;
    fn GetProcAddress(module: Ptr, name: *const u8) -> Ptr;
    fn VirtualProtect(at: usize, size: usize, protect: u32, old: *mut u32) -> i32;
    fn GetCurrentProcessId() -> u32;
}
#[link(name = "user32")]
unsafe extern "system" {
    fn GetAsyncKeyState(key: i32) -> i16;
    fn GetForegroundWindow() -> Ptr;
    fn GetWindowThreadProcessId(window: Ptr, process: *mut u32) -> u32;
}

const FAIL: Hr = 0x8000_4005_u32 as i32;
const CTRL: i32 = 0x11;
/// Ctrl with F10, F11 and F12.
const HOTKEYS: [(i32, &str); 3] = [(0x79, "menu"), (0x7A, "fps"), (0x7B, "mark")];

/// The number keys, on the top row and on the number pad. The game's orders are given with these.
fn number_keys() -> impl Iterator<Item = (i32, i32)> {
    (0..10).flat_map(|n| [(0x30 + n, n), (0x60 + n, n)])
}

pub fn wanted() -> bool {
    std::env::var("KA_PLAY").is_ok_and(|v| v == "1")
}

pub fn watch_hotkeys() {
    let play = wanted();
    std::thread::spawn(move || {
        let mut down = [false; 3];
        let mut numbers = [false; 20];
        loop {
            std::thread::sleep(Duration::from_millis(30));
            tools::keep_menu_keys();
            if let Some(page) = tools::new_page() {
                gamelog::note(&format!("developer menu page: {page}"));
            }
            if !play {
                continue;
            }
            let held = |key| unsafe { GetAsyncKeyState(key) } < 0;
            let mut owner = 0;
            unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut owner) };
            let in_front = owner == unsafe { GetCurrentProcessId() };
            // The lowest bit says the key went down since the last look, so quick taps count too.
            // Asking also clears it, so ask even when another program is in front.
            for (i, (key, number)) in number_keys().enumerate() {
                let state = unsafe { GetAsyncKeyState(key) };
                if in_front && !numbers[i] && (state < 0 || state & 1 != 0) {
                    gamelog::note(&format!("KEY {number}"));
                }
                numbers[i] = state < 0;
            }
            let ours = in_front && held(CTRL);
            for (i, (key, name)) in HOTKEYS.iter().enumerate() {
                let now = ours && held(*key);
                if now && !down[i] {
                    gamelog::note(&tools::run(name));
                }
                down[i] = now;
            }
        }
    });
}

/// The real function called `name` (zero-terminated).
fn system(name: &[u8]) -> Ptr {
    let mut path = [0u8; 300];
    let n = unsafe { GetSystemDirectoryA(path.as_mut_ptr(), 260) } as usize;
    path[n..n + 12].copy_from_slice(b"\\dinput.dll\0");
    unsafe {
        let module = LoadLibraryA(path.as_ptr());
        if module.is_null() {
            return module;
        }
        GetProcAddress(module, name.as_ptr())
    }
}

pub unsafe fn create_a(h: Ptr, version: u32, out: *mut Ptr, outer: Ptr) -> Hr {
    let f = system(b"DirectInputCreateA\0");
    if f.is_null() {
        return FAIL;
    }
    let f: unsafe extern "system" fn(Ptr, u32, *mut Ptr, Ptr) -> Hr =
        unsafe { std::mem::transmute(f) };
    let hr = unsafe { f(h, version, out, outer) };
    log(&format!("real DirectInputCreateA {hr:#x}"));
    if hr == OK {
        unsafe { replace(*out, 3, create_device as *const () as usize) };
    }
    hr
}

pub unsafe fn create_ex(h: Ptr, version: u32, iid: Ptr, out: *mut Ptr, outer: Ptr) -> Hr {
    let f = system(b"DirectInputCreateEx\0");
    if f.is_null() {
        return FAIL;
    }
    let f: unsafe extern "system" fn(Ptr, u32, Ptr, *mut Ptr, Ptr) -> Hr =
        unsafe { std::mem::transmute(f) };
    let hr = unsafe { f(h, version, iid, out, outer) };
    log(&format!("real DirectInputCreateEx {hr:#x}"));
    hr
}

/// Method table slots we took over: where the slot is, and what was in it.
static TAKEN: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());

/// Puts `with` in one slot of an object's method table and remembers the original.
unsafe fn replace(object: Ptr, slot: usize, with: usize) {
    let at = unsafe { *(object as *const usize) } + slot * 4;
    let mut taken = TAKEN.lock().unwrap_or_else(|e| e.into_inner());
    if taken.iter().any(|t| t.0 == at) {
        return;
    }
    let mut old = 0;
    unsafe {
        if VirtualProtect(at, 4, 0x40, &mut old) != 0 {
            taken.push((at, *(at as *const usize)));
            *(at as *mut usize) = with;
            VirtualProtect(at, 4, old, &mut old);
        }
    }
}
unsafe fn original(object: Ptr, slot: usize) -> usize {
    let at = unsafe { *(object as *const usize) } + slot * 4;
    let taken = TAKEN.lock().unwrap_or_else(|e| e.into_inner());
    taken.iter().find(|t| t.0 == at).map_or(0, |t| t.1)
}

unsafe extern "system" fn create_device(
    this: Ptr,
    guid: *const [u8; 16],
    out: *mut Ptr,
    outer: Ptr,
) -> Hr {
    let hr = unsafe {
        let f: unsafe extern "system" fn(Ptr, *const [u8; 16], *mut Ptr, Ptr) -> Hr =
            std::mem::transmute(original(this, 3));
        f(this, guid, out, outer)
    };
    log(&format!("real CreateDevice {:#04x} {hr:#x}", unsafe {
        (*guid)[0]
    }));
    if hr == OK {
        unsafe {
            replace(*out, 7, acquire as *const () as usize);
            replace(*out, 13, cooperative as *const () as usize);
        };
    }
    hr
}

/// The game wants the mouse to itself. Windows can refuse that, and the game then gives up,
/// so ask for shared use before giving up too.
unsafe extern "system" fn cooperative(this: Ptr, window: Ptr, flags: u32) -> Hr {
    let f: unsafe extern "system" fn(Ptr, Ptr, u32) -> Hr =
        unsafe { std::mem::transmute(original(this, 13)) };
    let hr = unsafe { f(this, window, flags) };
    log(&format!("real SetCooperativeLevel {flags:#x} {hr:#x}"));
    if hr >= 0 || flags & 1 == 0 {
        return hr;
    }
    let shared = flags & !1 | 2;
    let hr = unsafe { f(this, window, shared) };
    log(&format!("real SetCooperativeLevel {shared:#x} {hr:#x}"));
    hr
}

/// Windows only hands over the mouse while the game is the window in front. The game asks once
/// at the start and gives up if that fails, so wait a little for the player to get there.
unsafe extern "system" fn acquire(this: Ptr) -> Hr {
    static WAITS: AtomicU32 = AtomicU32::new(100);
    let f: unsafe extern "system" fn(Ptr) -> Hr = unsafe { std::mem::transmute(original(this, 7)) };
    let first = unsafe { f(this) };
    let mut hr = first;
    while hr < 0 && WAITS.load(Ordering::Relaxed) > 0 {
        if WAITS.fetch_sub(1, Ordering::Relaxed) == 100 {
            log(&format!(
                "real Acquire {hr:#x}, waiting for the game to be in front"
            ));
        }
        std::thread::sleep(Duration::from_millis(100));
        hr = unsafe { f(this) };
    }
    if first < 0 && hr >= 0 {
        log("real Acquire worked after waiting");
    }
    hr
}
