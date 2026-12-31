//! Bittraker: a text field drawn by the overlay keeps the keyboard for itself.
//!
//! Decided inside the window procedure, key by key: a key pressed while the field has the keyboard belongs to the field
//! until it is released, and a key the game saw go down is always released to the game. So nothing gets stuck.
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{MapVirtualKeyW, MAPVK_VK_TO_VSC, MAPVK_VSC_TO_VK_EX};
use windows::Win32::UI::WindowsAndMessaging::*;

/// What the field wants from the keyboard.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Wants {
    /// Every key but Esc.
    pub text: bool,
    /// Esc.
    pub esc: bool,
}

/// Scan code of Esc, also its DirectInput code.
const ESC: usize = 1;
/// Without a frame for this long the game gets its keyboard back.
const STALE_MS: u32 = 2000;

/// One stream of key events.
pub struct Gate {
    ours: [bool; 512],
    seen: [bool; 512],
}
impl Default for Gate {
    fn default() -> Self {
        Self::new()
    }
}
impl Gate {
    /// No key held.
    pub const fn new() -> Self {
        Self { ours: [false; 512], seen: [false; 512] }
    }

    /// Whether this event must be kept from the game.
    pub fn key(&mut self, key: usize, down: bool, wants: Wants) -> bool {
        let (ours, seen) = (&mut self.ours[key & 511], &mut self.seen[key & 511]);
        if !down {
            let block = *ours && !*seen;
            (*ours, *seen) = (false, false);
            return block;
        }
        if *ours {
            return true;
        }
        if if key == ESC { wants.esc } else { wants.text } {
            // Held since before the field was open: the game still has to see it go up.
            *ours = !*seen;
            return true;
        }
        *seen = true;
        false
    }
}

struct State {
    message: Gate,
    raw: Gate,
    direct: Gate,
    polled: Gate,
    queued: Gate,
    /// The last key down was kept: so are the characters it makes.
    kept: bool,
    typed: Vec<char>,
}
static STATE: Mutex<State> = Mutex::new(State {
    message: Gate::new(),
    raw: Gate::new(),
    direct: Gate::new(),
    polled: Gate::new(),
    queued: Gate::new(),
    kept: false,
    typed: Vec::new(),
});
/// Bits 0 and 1: text and Esc. The rest: when it was said, in units of 4 ms.
static WANTS: AtomicU32 = AtomicU32::new(0);
/// When the overlay last said that a screen of its own covers the game, or 0.
static COVER: AtomicU32 = AtomicU32::new(0);
/// When it stopped covering the game. The key that closed it is still down, and the game may not have looked yet.
static CLOSED: AtomicU32 = AtomicU32::new(0);
const CLOSED_MS: u32 = 80;

fn now() -> u32 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u32).unwrap_or(0) & !3
}

/// Call every frame.
pub fn set(w: Wants) {
    WANTS.store(if w == Wants::default() { 0 } else { now() | w.text as u32 | (w.esc as u32) << 1 }, Relaxed);
}
/// A screen of the overlay covers the game: no key reaches it, and nothing is typed either. Call every frame.
pub fn cover(on: bool) {
    if COVER.swap(if on { now() | 1 } else { 0 }, Relaxed) != 0 && !on {
        CLOSED.store(now() | 1, Relaxed);
    }
}
/// The key that is a command of the overlay right now: scan code, then virtual key. 0: none.
static OWN: AtomicU32 = AtomicU32::new(0);
static OWN_AT: AtomicU32 = AtomicU32::new(0);
/// The overlay uses this virtual key itself: the game does not see it. 0 gives it back. Call every frame.
pub fn own(key: u32) {
    let old = OWN.load(Relaxed);
    if old >> 16 != key {
        let scan = if key == 0 { 0 } else { unsafe { MapVirtualKeyW(key, MAPVK_VK_TO_VSC) } };
        OWN.store(key << 16 | scan & 0x7f, Relaxed);
    }
    OWN_AT.store(now(), Relaxed);
}
/// `key` as the gates count: a scan code, or 256 + the virtual key.
fn owned(key: usize) -> bool {
    let o = OWN.load(Relaxed) as usize;
    o != 0 && now().wrapping_sub(OWN_AT.load(Relaxed)) <= STALE_MS && (if key < 256 { key == o & 0xff } else { key - 256 == o >> 16 })
}
fn with_own(key: usize, w: Wants) -> Wants {
    Wants { text: w.text || owned(key), esc: w.esc }
}
fn covered() -> bool {
    let c = COVER.load(Relaxed);
    let e = CLOSED.load(Relaxed);
    c != 0 && now().wrapping_sub(c & !3) <= STALE_MS || e != 0 && now().wrapping_sub(e & !3) <= CLOSED_MS
}
/// Keys the game saw go down in window messages and that are still held: tells it they went up.
pub fn release(window: HWND) {
    let held: Vec<usize> = match STATE.lock() {
        Ok(s) => (0..512).filter(|k| s.message.seen[*k]).collect(),
        _ => return,
    };
    for k in held {
        // Bit 7 of the index: an extended key.
        let scan = if k < 256 { k & 0x7f | (k >> 7) << 8 } else { 0 };
        let code = (k & 0x7f | if k & 0x80 != 0 { 0xe000 } else { 0 }) as u32;
        let key = if k < 256 { unsafe { MapVirtualKeyW(code, MAPVK_VSC_TO_VK_EX) as usize } } else { k - 256 };
        let up = LPARAM((scan << 16 | 0xc000_0001) as isize);
        let _ = unsafe { PostMessageW(Some(window), WM_KEYUP, WPARAM(key), up) };
    }
}
fn wants() -> Wants {
    let w = WANTS.load(Relaxed);
    if w & 3 == 0 || now().wrapping_sub(w & !3) > STALE_MS {
        return Wants::default();
    }
    Wants { text: w & 1 != 0, esc: w & 2 != 0 }
}
/// What is kept from the game: what the field wants, or everything.
fn kept() -> Wants {
    if covered() { Wants { text: true, esc: true } } else { wants() }
}
/// Characters typed since the last call. Backspace, Enter, Esc and Ctrl+letter come as control characters.
pub fn take() -> Vec<char> {
    STATE.lock().map(|mut s| std::mem::take(&mut s.typed)).unwrap_or_default()
}
/// Hides from a DirectInput keyboard state (one byte per scan code) the keys that belong to the field.
pub fn mask(state: &mut [u8]) {
    let (w, Ok(mut s)) = (kept(), STATE.lock()) else { return };
    for (k, b) in state.iter_mut().enumerate() {
        if s.direct.key(k, *b & 0x80 != 0, with_own(k, w)) {
            *b = 0;
        }
    }
}

/// Whether an event of the DirectInput keyboard queue (scan code) must be kept from the game.
pub fn queued(key: usize, down: bool) -> bool {
    let (w, Ok(mut s)) = (kept(), STATE.lock()) else { return false };
    s.queued.key(key & 255, down, with_own(key & 255, w))
}

/// Whether a key that the game asked Windows about, by virtual key, must look released to it.
pub fn polled(key: usize, down: bool) -> bool {
    // The mouse buttons belong to the overlay's screen, not to the field.
    if matches!(key, 1 | 2 | 4 | 5 | 6) {
        return covered();
    }
    let (w, Ok(mut s)) = (kept(), STATE.lock()) else { return false };
    let key = if key == 0x1b { ESC } else { 256 + (key & 255) };
    s.polled.key(key, down, with_own(key, w))
}

/// Whether a window message must be kept from the game. `raw`: key and whether it went down, of a keyboard `WM_INPUT`.
#[doc(hidden)]
pub fn blocks(msg: u32, WPARAM(w): WPARAM, LPARAM(l): LPARAM, raw: Option<(usize, bool)>) -> bool {
    let (field, wants) = (wants(), kept());
    let Ok(mut s) = STATE.lock() else { return false };
    match msg {
        // The key up may go to another window.
        WM_KILLFOCUS => {
            (s.message, s.raw, s.direct, s.polled, s.queued) = (Gate::new(), Gate::new(), Gate::new(), Gate::new(), Gate::new());
            s.kept = false;
            false
        },
        WM_INPUT => raw.is_some_and(|(k, down)| s.raw.key(k, down, with_own(k, wants))),
        WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP => {
            // Alt+F4 is the window's, not the field's.
            if msg == WM_SYSKEYDOWN && w == 0x73 {
                return false;
            }
            let scan = (l >> 16) as usize & 0x7f | (l >> 24) as usize % 2 << 7;
            let down = matches!(msg, WM_KEYDOWN | WM_SYSKEYDOWN);
            // Synthetic keys may have no scan code.
            let key = if scan == 0 { 256 + (w & 255) } else { scan };
            let block = s.message.key(key, down, with_own(key, wants));
            if down {
                s.kept = block;
            }
            block
        },
        WM_CHAR | WM_DEADCHAR | WM_SYSCHAR | WM_SYSDEADCHAR if s.kept => {
            if msg == WM_CHAR && (field.text || field.esc) && s.typed.len() < 256 {
                s.typed.extend(char::from_u32(w as u32));
            }
            true
        },
        _ => false,
    }
}
