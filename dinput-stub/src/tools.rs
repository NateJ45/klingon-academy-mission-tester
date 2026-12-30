//! The developer tools Interplay left in the released `ka.exe` 1.0.2: the "cheat menu" and the
//! frame rate display. Both are switched by one number in memory, and nothing here runs unless
//! the program's code at the places that use those numbers is exactly as expected.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

/// Set to 1 to draw the developer menu.
const MENU: usize = 0x00A3_F9DC;
/// Set to 1 to draw the frame rate.
const FRAME_RATE: usize = 0x00A3_F9D8;
/// The game's own commands that flip those two, used to recognise the program.
const FLIP_MENU: usize = 0x006B_75D0;
const FLIP_FRAME_RATE: usize = 0x006B_7200;
/// Set to 1 to have the game save a picture as scrnNNNN.bmp, and the game's own code that does it.
const PICTURE: usize = 0x009A_6E2C;
const TAKE_PICTURE: usize = 0x004C_3944;
/// How many key lists are stacked up, and the address of each. The last one is in use.
const LISTS: usize = 0x009A_5F04;
const LIST: usize = 0x009A_5CDC;
/// A key list holds one command number per key code. Commands 0 to 15 are the menu's 16 lines.
const KEYS_IN_LIST: usize = 0x21D;
/// The keys the menu shows next to its lines, in order.
const MENU_KEYS: [u8; 16] = *b";asdfghjkl.\r+-*/";

#[link(name = "kernel32")]
unsafe extern "system" {
    fn IsBadReadPtr(at: usize, size: usize) -> i32;
    fn IsBadWritePtr(at: usize, size: usize) -> i32;
}

/// The menu page that is open. Its first number is the address of its name.
const PAGE: usize = 0x009A_4F98;

struct Borrowed {
    list: usize,
    before: [i32; 16],
}
static BORROWED: Mutex<Option<Borrowed>> = Mutex::new(None);
static MARKS: AtomicU32 = AtomicU32::new(0);

fn known_program() -> bool {
    // mov ecx, [number]   and   mov [number], 1
    [
        (FLIP_MENU, [0x8B, 0x0D], MENU),
        (FLIP_FRAME_RATE, [0x8B, 0x0D], FRAME_RATE),
        (TAKE_PICTURE, [0xC7, 0x05], PICTURE),
    ]
    .iter()
    .all(|&(code, start, number)| {
        let mut want = start.to_vec();
        want.extend_from_slice(&(number as u32).to_le_bytes());
        unsafe {
            IsBadReadPtr(code, want.len()) == 0
                && std::slice::from_raw_parts(code as *const u8, want.len()) == want
        }
    })
}

fn read(at: usize) -> i32 {
    unsafe { (at as *const i32).read_volatile() }
}
fn write(at: usize, value: i32) {
    unsafe { (at as *mut i32).write_volatile(value) }
}

fn current_list() -> Option<usize> {
    let count = usize::try_from(read(LISTS))
        .ok()
        .filter(|n| (1..64).contains(n))?;
    let list = read(LIST + count * 4) as usize;
    (list != 0 && unsafe { IsBadWritePtr(list, KEYS_IN_LIST * 4) } == 0).then_some(list)
}

/// While the menu is up its keys run its lines. The keys' own commands come back afterwards.
/// Called often, because the game swaps key lists when a mission starts or ends.
pub fn keep_menu_keys() {
    if !known_program() {
        return;
    }
    let mut borrowed = BORROWED.lock().unwrap_or_else(|e| e.into_inner());
    let list = current_list();
    let slot = |list: usize, i: usize| list + MENU_KEYS[i] as usize * 4;
    if read(MENU) == 0 {
        if let Some(b) = borrowed.take()
            && list == Some(b.list)
        {
            for (i, &before) in b.before.iter().enumerate() {
                if read(slot(b.list, i)) == i as i32 {
                    write(slot(b.list, i), before);
                }
            }
        }
    } else if let Some(list) = list
        && borrowed.as_ref().is_none_or(|b| b.list != list)
    {
        let before = std::array::from_fn(|i| read(slot(list, i)));
        for i in 0..16 {
            write(slot(list, i), i as i32);
        }
        *borrowed = Some(Borrowed { list, before });
    }
}

fn flip(number: usize) -> &'static str {
    let on = read(number) == 0;
    write(number, on as i32);
    if on { "on" } else { "off" }
}

/// The name of the open menu page, when it is not the one seen last time.
pub fn new_page() -> Option<String> {
    static LAST: AtomicU32 = AtomicU32::new(0);
    if !known_program() || read(MENU) == 0 {
        return None;
    }
    let page = read(PAGE) as u32;
    if LAST.swap(page, Ordering::Relaxed) == page || unsafe { IsBadReadPtr(page as usize, 4) } != 0
    {
        return None;
    }
    Some(crate::gamelog::text_at(read(page as usize) as usize))
}

/// Runs one of the hotkeys. Returns the line for the log.
pub fn run(name: &str) -> String {
    if name == "mark" {
        let n = MARKS.fetch_add(1, Ordering::Relaxed) + 1;
        if known_program() {
            write(PICTURE, 1);
        }
        return format!("BUG MARK {n}");
    }
    if !known_program() {
        return format!("{name}: this ka.exe is not the version I know, nothing done");
    }
    match name {
        "menu" => {
            let now = flip(MENU);
            keep_menu_keys();
            format!("developer menu {now}")
        }
        "fps" => format!("frame rate {}", flip(FRAME_RATE)),
        _ => format!("{name}: no such tool"),
    }
}
