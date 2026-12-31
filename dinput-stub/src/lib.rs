//! Stand-in `DINPUT.dll` for unattended test runs of Klingon Academy.
//!
//! It never touches the real mouse or keyboard. It logs what the game asks for to
//! `KA_TEST_LOG`, and plays input from the text file named in `KA_TEST_INPUT`, which is
//! followed as it grows. One command per line:
//!
//! ```text
//! down <scancode>     up <scancode>     tap <scancode>
//! move <dx> <dy>      press <button>    release <button>
//! hotkey menu         hotkey fps        hotkey mark
//! speed <1 to 16>
//! fps <highest frame rate, 0 for no limit>
//! ```
//!
//! With `KA_PLAY=1` it does the opposite: the real mouse and keyboard work as usual, and
//! Ctrl+F10, F11 and F12 run the three hotkeys.
//!
//! Only for a separate test copy of the game.
#![cfg(all(windows, target_arch = "x86"))]
#![allow(non_snake_case)]

mod clock;
mod crash;
mod frames;
mod gamelog;
mod real;
mod tools;

use std::collections::VecDeque;
use std::ffi::c_void;
use std::io::{Read, Seek, SeekFrom, Write};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{LazyLock, Mutex, Once};
use std::time::Duration;

type Hr = i32;
type Ptr = *mut c_void;
const OK: Hr = 0;
const NOT_IMPL: Hr = 0x8000_4001_u32 as i32;
const DEVICE_NOT_FOUND: Hr = 0x8004_0154_u32 as i32;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetTickCount() -> u32;
    fn SetEvent(h: Ptr) -> i32;
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Keyboard,
    Mouse,
}

#[derive(Clone, Copy)]
struct Event {
    ofs: u32,
    data: u32,
    time: u32,
    seq: u32,
}

struct State {
    keys: [u8; 256],
    buttons: [u8; 4],
    dx: i32,
    dy: i32,
    key_events: VecDeque<Event>,
    mouse_events: VecDeque<Event>,
    notify: [usize; 2],
}

static STATE: Mutex<State> = Mutex::new(State {
    keys: [0; 256],
    buttons: [0; 4],
    dx: 0,
    dy: 0,
    key_events: VecDeque::new(),
    mouse_events: VecDeque::new(),
    notify: [0; 2],
});
static SEQ: AtomicU32 = AtomicU32::new(1);
static START: Once = Once::new();
static LOG: Mutex<()> = Mutex::new(());

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

fn log(text: &str) {
    let Ok(path) = std::env::var("KA_TEST_LOG") else {
        return;
    };
    let _guard = LOG.lock();
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(f, "{} {text}", unsafe { GetTickCount() });
    }
}

impl State {
    fn push(&mut self, kind: Kind, ofs: u32, data: u32) {
        let event = Event {
            ofs,
            data,
            time: unsafe { GetTickCount() },
            seq: SEQ.fetch_add(1, Ordering::Relaxed),
        };
        let queue = match kind {
            Kind::Keyboard => &mut self.key_events,
            Kind::Mouse => &mut self.mouse_events,
        };
        if queue.len() >= 256 {
            queue.pop_front();
        }
        queue.push_back(event);
        let handle = self.notify[kind as usize];
        if handle != 0 {
            unsafe { SetEvent(handle as Ptr) };
        }
    }
    fn key(&mut self, code: usize, down: bool) {
        let v = if down { 0x80 } else { 0 };
        if let Some(k) = self.keys.get_mut(code) {
            *k = v;
            self.push(Kind::Keyboard, code as u32, v as u32);
        }
    }
    fn button(&mut self, n: usize, down: bool) {
        let v = if down { 0x80 } else { 0 };
        if let Some(b) = self.buttons.get_mut(n) {
            *b = v;
            self.push(Kind::Mouse, 12 + n as u32, v as u32);
        }
    }
}

fn number(s: Option<&str>) -> Option<i32> {
    let s = s?;
    match s.strip_prefix("0x") {
        Some(h) => i32::from_str_radix(h, 16).ok(),
        None => s.parse().ok(),
    }
}

fn play(line: &str) {
    let mut words = line.split_whitespace();
    let Some(verb) = words.next() else { return };
    let a = number(words.next());
    let b = number(words.next());
    log(&format!("input {line}"));
    if verb == "hotkey" {
        gamelog::note(&tools::run(line.split_whitespace().nth(1).unwrap_or("")));
        return;
    }
    match (verb, a, b) {
        ("speed", Some(n), _) => gamelog::note(&clock::set_speed(n.max(1) as u32)),
        ("fps", Some(n), _) => gamelog::note(&frames::set_limit(n.max(0) as u32)),
        ("down", Some(c), _) => state().key(c as usize, true),
        ("up", Some(c), _) => state().key(c as usize, false),
        ("tap", Some(c), _) => {
            state().key(c as usize, true);
            std::thread::sleep(Duration::from_millis(80));
            state().key(c as usize, false);
        }
        ("press", Some(n), _) => state().button(n as usize, true),
        ("release", Some(n), _) => state().button(n as usize, false),
        ("move", Some(x), Some(y)) => {
            let mut s = state();
            s.dx += x;
            s.dy += y;
            s.push(Kind::Mouse, 0, x as u32);
            s.push(Kind::Mouse, 4, y as u32);
        }
        _ => log("input line not understood"),
    }
}

fn follow_input() {
    let Ok(path) = std::env::var("KA_TEST_INPUT") else {
        return;
    };
    std::thread::spawn(move || {
        let mut at = 0u64;
        let mut rest = String::new();
        loop {
            if let Ok(mut f) = std::fs::File::open(&path) {
                let mut new = String::new();
                if f.seek(SeekFrom::Start(at)).is_ok() && f.read_to_string(&mut new).is_ok() {
                    at += new.len() as u64;
                    rest.push_str(&new);
                }
            }
            while let Some(end) = rest.find('\n') {
                let line: String = rest.drain(..=end).collect();
                play(line.trim());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    });
}

#[repr(C)]
struct Device {
    vtable: *const [usize; 29],
    kind: Kind,
}
#[repr(C)]
struct Input {
    vtable: *const [usize; 10],
}

/// A method we do not support: logs its name and returns "not implemented".
macro_rules! missing {
    ($name:ident, $text:literal, $($arg:ident),*) => {
        unsafe extern "system" fn $name(_this: Ptr, $($arg: u32),*) -> Hr {
            log(concat!("NOT IMPLEMENTED ", $text));
            $(let _ = $arg;)*
            NOT_IMPL
        }
    };
}

unsafe extern "system" fn query(this: Ptr, _iid: *const [u8; 16], out: *mut Ptr) -> Hr {
    log("QueryInterface");
    unsafe { *out = this };
    OK
}
unsafe extern "system" fn add_ref(_this: Ptr) -> u32 {
    2
}
unsafe extern "system" fn release(_this: Ptr) -> u32 {
    1
}

unsafe extern "system" fn create_device(
    _t: Ptr,
    guid: *const [u8; 16],
    out: *mut Ptr,
    _o: Ptr,
) -> Hr {
    // GUID_SysMouse and GUID_SysKeyboard differ only in the first byte: 0x60 and 0x61.
    let g = unsafe { *guid };
    let kind = match g[..4] {
        [0x60, 0x2b, 0x1d, 0x6f] => Kind::Mouse,
        [0x61, 0x2b, 0x1d, 0x6f] => Kind::Keyboard,
        _ => {
            log(&format!("CreateDevice unknown {g:02x?}"));
            return DEVICE_NOT_FOUND;
        }
    };
    log(&format!("CreateDevice {kind:?}"));
    let device = Box::new(Device {
        vtable: &TABLES.1,
        kind,
    });
    unsafe { *out = Box::into_raw(device) as Ptr };
    OK
}
unsafe extern "system" fn enum_devices(_t: Ptr, class: u32, _cb: Ptr, _r: Ptr, flags: u32) -> Hr {
    log(&format!(
        "EnumDevices class={class} flags={flags:#x}: none reported"
    ));
    OK
}
unsafe extern "system" fn initialize(_t: Ptr, _h: Ptr, _v: u32) -> Hr {
    OK
}

fn kind_of(this: Ptr) -> Kind {
    unsafe { (*(this as *const Device)).kind }
}
unsafe extern "system" fn capabilities(this: Ptr, caps: *mut u32) -> Hr {
    let kind = kind_of(this);
    let (dev_type, axes, buttons) = match kind {
        Kind::Mouse => (2 | 0x100, 3, 3),
        Kind::Keyboard => (3 | 0x400, 0, 128),
    };
    log(&format!("GetCapabilities {kind:?}"));
    unsafe {
        *caps.add(1) = 1; // attached
        *caps.add(2) = dev_type;
        *caps.add(3) = axes;
        *caps.add(4) = buttons;
        *caps.add(5) = 0;
    }
    OK
}
unsafe extern "system" fn ok1(_t: Ptr, _a: u32) -> Hr {
    OK
}
unsafe extern "system" fn set_property(this: Ptr, id: u32, _p: Ptr) -> Hr {
    log(&format!("SetProperty {:?} {id}", kind_of(this)));
    OK
}
unsafe extern "system" fn acquire(this: Ptr) -> Hr {
    static LOGGED: [Once; 2] = [Once::new(), Once::new()];
    let kind = kind_of(this);
    LOGGED[kind as usize].call_once(|| log(&format!("first Acquire {kind:?}")));
    OK
}
unsafe extern "system" fn ok0(_t: Ptr) -> Hr {
    OK
}
unsafe extern "system" fn device_state(this: Ptr, size: u32, out: *mut u8) -> Hr {
    let mut s = state();
    let mut bytes = Vec::with_capacity(256);
    match kind_of(this) {
        Kind::Keyboard => bytes.extend_from_slice(&s.keys),
        Kind::Mouse => {
            bytes.extend_from_slice(&s.dx.to_le_bytes());
            bytes.extend_from_slice(&s.dy.to_le_bytes());
            bytes.extend_from_slice(&[0; 4]);
            bytes.extend_from_slice(&s.buttons);
            (s.dx, s.dy) = (0, 0);
        }
    }
    bytes.resize(size as usize, 0);
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, size as usize) };
    OK
}
unsafe extern "system" fn device_data(
    this: Ptr,
    size: u32,
    out: *mut u8,
    count: *mut u32,
    flags: u32,
) -> Hr {
    let mut s = state();
    let queue = match kind_of(this) {
        Kind::Keyboard => &mut s.key_events,
        Kind::Mouse => &mut s.mouse_events,
    };
    let n = (unsafe { *count } as usize).min(queue.len());
    if !out.is_null() {
        for (i, e) in queue.iter().take(n).enumerate() {
            let at = unsafe { out.add(i * size as usize) as *mut u32 };
            for (k, v) in [e.ofs, e.data, e.time, e.seq].into_iter().enumerate() {
                unsafe { at.add(k).write_unaligned(v) };
            }
        }
    }
    if flags & 1 == 0 {
        queue.drain(..n);
    }
    unsafe { *count = n as u32 };
    OK
}
unsafe extern "system" fn data_format(this: Ptr, f: *const u32) -> Hr {
    log(&format!(
        "SetDataFormat {:?} size={}",
        kind_of(this),
        unsafe { *f.add(3) }
    ));
    OK
}
unsafe extern "system" fn notification(this: Ptr, handle: Ptr) -> Hr {
    log(&format!("SetEventNotification {:?}", kind_of(this)));
    state().notify[kind_of(this) as usize] = handle as usize;
    OK
}
unsafe extern "system" fn cooperative(this: Ptr, _hwnd: Ptr, flags: u32) -> Hr {
    log(&format!(
        "SetCooperativeLevel {:?} flags={flags:#x}",
        kind_of(this)
    ));
    OK
}

missing!(get_device_status, "GetDeviceStatus", _a);
missing!(control_panel, "RunControlPanel", _a, _b);
missing!(find_device, "FindDevice", _a, _b, _c);
missing!(create_device_ex, "CreateDeviceEx", _a, _b, _c, _d);
missing!(enum_objects, "EnumObjects", _a, _b, _c);
missing!(get_property, "GetProperty", _a, _b);
missing!(object_info, "GetObjectInfo", _a, _b, _c);
missing!(device_info, "GetDeviceInfo", _a);
missing!(device_init, "Device.Initialize", _a, _b, _c);
missing!(create_effect, "CreateEffect", _a, _b, _c, _d);
missing!(enum_effects, "EnumEffects", _a, _b, _c);
missing!(effect_info, "GetEffectInfo", _a, _b);
missing!(enum_created, "EnumCreatedEffectObjects", _a, _b, _c);
missing!(send_data, "SendDeviceData", _a, _b, _c, _d);
missing!(effects_file, "Effects in file", _a, _b, _c, _d);

/// Method tables, in the order DirectInput 7 defines them. Older versions use the start of each.
static TABLES: LazyLock<([usize; 10], [usize; 29])> = LazyLock::new(|| {
    let q = query as *const () as usize;
    let a = add_ref as *const () as usize;
    let r = release as *const () as usize;
    let input = [
        q,
        a,
        r,
        create_device as *const () as usize,
        enum_devices as *const () as usize,
        get_device_status as *const () as usize,
        control_panel as *const () as usize,
        initialize as *const () as usize,
        find_device as *const () as usize,
        create_device_ex as *const () as usize,
    ];
    let device = [
        q,
        a,
        r,
        capabilities as *const () as usize,
        enum_objects as *const () as usize,
        get_property as *const () as usize,
        set_property as *const () as usize,
        acquire as *const () as usize,
        ok0 as *const () as usize, // Unacquire
        device_state as *const () as usize,
        device_data as *const () as usize,
        data_format as *const () as usize,
        notification as *const () as usize,
        cooperative as *const () as usize,
        object_info as *const () as usize,
        device_info as *const () as usize,
        control_panel as *const () as usize,
        device_init as *const () as usize,
        create_effect as *const () as usize,
        enum_effects as *const () as usize,
        effect_info as *const () as usize,
        ok1 as *const () as usize, // GetForceFeedbackState
        ok1 as *const () as usize, // SendForceFeedbackCommand
        enum_created as *const () as usize,
        ok1 as *const () as usize, // Escape
        ok0 as *const () as usize, // Poll
        send_data as *const () as usize,
        effects_file as *const () as usize,
        effects_file as *const () as usize,
    ];
    (input, device)
});

/// Runs when the game loads the library, before the game's own code.
#[cfg(not(test))]
#[unsafe(no_mangle)]
extern "system" fn DllMain(_module: Ptr, reason: u32, _reserved: Ptr) -> i32 {
    if reason == 1 {
        crash::install();
        log(&gamelog::install());
    }
    1
}

fn start() {
    crash::install();
    START.call_once(|| {
        if let Some(result) = clock::install() {
            log(&result);
            gamelog::note(&result);
        }
        let result = frames::install();
        log(&result);
        gamelog::note(&result);
        frames::watch(log);
        follow_input();
        real::watch_hotkeys();
    });
}

fn create(out: *mut Ptr, version: u32, name: &str) -> Hr {
    log(&format!("{name} version={version:#x}"));
    let input = Box::new(Input { vtable: &TABLES.0 });
    unsafe { *out = Box::into_raw(input) as Ptr };
    OK
}

/// # Safety
/// Called by the game with a valid `out` pointer.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DirectInputCreateA(
    h: Ptr,
    version: u32,
    out: *mut Ptr,
    o: Ptr,
) -> Hr {
    start();
    if real::wanted() {
        return unsafe { real::create_a(h, version, out, o) };
    }
    create(out, version, "DirectInputCreateA")
}

/// # Safety
/// Called by the game with a valid `out` pointer.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DirectInputCreateEx(
    h: Ptr,
    version: u32,
    iid: Ptr,
    out: *mut Ptr,
    o: Ptr,
) -> Hr {
    start();
    if real::wanted() {
        return unsafe { real::create_ex(h, version, iid, out, o) };
    }
    create(out, version, "DirectInputCreateEx")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_can_be_decimal_or_hex() {
        assert_eq!(number(Some("0x1c")), Some(28));
        assert_eq!(number(Some("-5")), Some(-5));
        assert_eq!(number(Some("enter")), None);
    }

    #[test]
    fn a_key_press_reaches_the_keyboard_state() {
        play("down 0x1c");
        assert_eq!(state().keys[0x1c], 0x80);
        play("up 0x1c");
        assert_eq!(state().keys[0x1c], 0);
        assert!(state().key_events.len() >= 2);
    }
}
