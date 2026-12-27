//! Bittraker: a text field drawn by the overlay keeps the keyboard for itself.
//!
//! Decided inside the window procedure, key by key: a key pressed while the field has the keyboard belongs to the field
//! until it is released, and a key the game saw go down is always released to the game. So nothing gets stuck.
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::{LPARAM, WPARAM};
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
    /// The last key down was kept: so are the characters it makes.
    kept: bool,
    typed: Vec<char>,
}
static STATE: Mutex<State> = Mutex::new(State {
    message: Gate::new(),
    raw: Gate::new(),
    direct: Gate::new(),
    kept: false,
    typed: Vec::new(),
});
/// Bits 0 and 1: text and Esc. The rest: when it was said, in units of 4 ms.
static WANTS: AtomicU32 = AtomicU32::new(0);

fn now() -> u32 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u32).unwrap_or(0) & !3
}

/// Call every frame.
pub fn set(w: Wants) {
    WANTS.store(if w == Wants::default() { 0 } else { now() | w.text as u32 | (w.esc as u32) << 1 }, Relaxed);
}
fn wants() -> Wants {
    let w = WANTS.load(Relaxed);
    if w & 3 == 0 || now().wrapping_sub(w & !3) > STALE_MS {
        return Wants::default();
    }
    Wants { text: w & 1 != 0, esc: w & 2 != 0 }
}
/// Characters typed since the last call. Backspace, Enter, Esc and Ctrl+letter come as control characters.
pub fn take() -> Vec<char> {
    STATE.lock().map(|mut s| std::mem::take(&mut s.typed)).unwrap_or_default()
}
/// Hides from a DirectInput keyboard state (one byte per scan code) the keys that belong to the field.
pub fn mask(state: &mut [u8]) {
    let (w, Ok(mut s)) = (wants(), STATE.lock()) else { return };
    for (k, b) in state.iter_mut().enumerate() {
        if s.direct.key(k, *b & 0x80 != 0, w) {
            *b = 0;
        }
    }
}

/// Whether a window message must be kept from the game. `raw`: key and whether it went down, of a keyboard `WM_INPUT`.
#[doc(hidden)]
pub fn blocks(msg: u32, WPARAM(w): WPARAM, LPARAM(l): LPARAM, raw: Option<(usize, bool)>) -> bool {
    let wants = wants();
    let Ok(mut s) = STATE.lock() else { return false };
    match msg {
        // The key up may go to another window.
        WM_KILLFOCUS => {
            (s.message, s.raw, s.direct, s.kept) = (Gate::new(), Gate::new(), Gate::new(), false);
            false
        },
        WM_INPUT => raw.is_some_and(|(k, down)| s.raw.key(k, down, wants)),
        WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP => {
            // Alt+F4 is the window's, not the field's.
            if msg == WM_SYSKEYDOWN && w == 0x73 {
                return false;
            }
            let scan = (l >> 16) as usize & 0x7f | (l >> 24) as usize % 2 << 7;
            let down = matches!(msg, WM_KEYDOWN | WM_SYSKEYDOWN);
            // Synthetic keys may have no scan code.
            let block = s.message.key(if scan == 0 { 256 + (w & 255) } else { scan }, down, wants);
            if down {
                s.kept = block;
            }
            block
        },
        WM_CHAR | WM_DEADCHAR | WM_SYSCHAR | WM_SYSDEADCHAR if s.kept => {
            if msg == WM_CHAR && s.typed.len() < 256 {
                s.typed.extend(char::from_u32(w as u32));
            }
            true
        },
        _ => false,
    }
}
