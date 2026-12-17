//! Passive low-level keyboard/mouse hooks (PLAN.md §3, §7).
//!
//! The callbacks only *observe*: they read the key/button, post a message to
//! the overlay window and always return `CallNextHookEx`, so input is never
//! blocked, changed or delayed. They do no I/O, allocation or locking
//! (Windows silently removes slow hooks). Injected events are ignored.

use std::sync::atomic::{AtomicUsize, Ordering};

use anyhow::Context as _;
use rusticle_core::keys::{Key, MouseButton};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, LLKHF_INJECTED, LLMHF_INJECTED,
    MSLLHOOKSTRUCT, PostMessageW, SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL,
    WH_MOUSE_LL, WM_APP, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SYSKEYDOWN, WM_XBUTTONDOWN,
    WM_XBUTTONUP,
};

/// Posted for each key event: `wparam` = virtual-key code, `lparam` = 1 down / 0 up.
pub const WM_APP_KEY: u32 = WM_APP + 1;
/// Posted for each mouse button/wheel event: `wparam` = [`MouseCode`],
/// `lparam` = 1 down / 0 up, or the signed wheel delta.
pub const WM_APP_MOUSE: u32 = WM_APP + 2;
/// Posted on every foreground window change: `wparam` = the new HWND.
pub const WM_APP_FOREGROUND: u32 = WM_APP + 3;

const MOUSE_LEFT: usize = 1;
const MOUSE_RIGHT: usize = 2;
const MOUSE_MIDDLE: usize = 3;
const MOUSE_X1: usize = 4;
const MOUSE_X2: usize = 5;
const MOUSE_WHEEL: usize = 6;

/// The overlay window the hooks post to (an HWND stored as usize; 0 = none).
static TARGET: AtomicUsize = AtomicUsize::new(0);

/// An installed hook; removed on drop.
pub struct Hook(HHOOK);

impl Drop for Hook {
    fn drop(&mut self) {
        // SAFETY: the hook came from SetWindowsHookExW and is removed once.
        let _ = unsafe { UnhookWindowsHookEx(self.0) };
    }
}

/// Sets the window that receives hook messages. Call before installing.
pub fn set_target(hwnd: HWND) {
    TARGET.store(hwnd.0 as usize, Ordering::Release);
}

pub fn install_keyboard() -> anyhow::Result<Hook> {
    // SAFETY: `keyboard_proc` matches HOOKPROC; low-level hooks need no
    // module handle and run on this (message-pumping) thread.
    let hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), None, 0) }
        .context("SetWindowsHookExW(WH_KEYBOARD_LL)")?;
    Ok(Hook(hook))
}

pub fn install_mouse() -> anyhow::Result<Hook> {
    // SAFETY: as above, for `mouse_proc`.
    let hook = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), None, 0) }
        .context("SetWindowsHookExW(WH_MOUSE_LL)")?;
    Ok(Hook(hook))
}

/// Queues a message to the overlay window. Safe to call from hook callbacks:
/// it never allocates or blocks.
pub fn post(msg: u32, wparam: usize, lparam: isize) {
    let target = TARGET.load(Ordering::Acquire);
    if target != 0 {
        // SAFETY: PostMessageW only queues the message; a stale handle makes
        // it fail harmlessly. Nothing here allocates or blocks.
        let _ = unsafe {
            PostMessageW(
                Some(HWND(target as *mut core::ffi::c_void)),
                msg,
                WPARAM(wparam),
                LPARAM(lparam),
            )
        };
    }
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: for HC_ACTION, `lparam` points to a KBDLLHOOKSTRUCT that is
        // valid for the duration of this call.
        let info = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        if !info.flags.contains(LLKHF_INJECTED) {
            let msg = wparam.0 as u32;
            let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            post(WM_APP_KEY, info.vkCode as usize, isize::from(down));
        }
    }
    // Always pass the event on; never swallow input.
    // SAFETY: forwards the exact arguments Windows gave us.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let msg = wparam.0 as u32;
    // Fast path: mouse moves are by far the most frequent event and never matter.
    if code == HC_ACTION as i32 && msg != WM_MOUSEMOVE {
        // SAFETY: for HC_ACTION, `lparam` points to an MSLLHOOKSTRUCT that is
        // valid for the duration of this call.
        let info = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        if info.flags & LLMHF_INJECTED == 0 {
            let high = (info.mouseData >> 16) as u16;
            let event = match msg {
                WM_LBUTTONDOWN => Some((MOUSE_LEFT, 1)),
                WM_LBUTTONUP => Some((MOUSE_LEFT, 0)),
                WM_RBUTTONDOWN => Some((MOUSE_RIGHT, 1)),
                WM_RBUTTONUP => Some((MOUSE_RIGHT, 0)),
                WM_MBUTTONDOWN => Some((MOUSE_MIDDLE, 1)),
                WM_MBUTTONUP => Some((MOUSE_MIDDLE, 0)),
                WM_XBUTTONDOWN | WM_XBUTTONUP => {
                    let button = if high == 1 { MOUSE_X1 } else { MOUSE_X2 };
                    Some((button, isize::from(msg == WM_XBUTTONDOWN)))
                }
                WM_MOUSEWHEEL => Some((MOUSE_WHEEL, isize::from(high as i16))),
                _ => None,
            };
            if let Some((what, value)) = event {
                post(WM_APP_MOUSE, what, value);
            }
        }
    }
    // Always pass the event on; never swallow input.
    // SAFETY: forwards the exact arguments Windows gave us.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// A decoded hook message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputEvent {
    Key {
        key: Key,
        down: bool,
    },
    /// Signed wheel delta (120 per notch, positive = away from the user).
    Wheel(i16),
}

/// Turns one of our posted messages back into an event. Unknown keys → None.
pub fn decode(msg: u32, wparam: usize, lparam: isize) -> Option<InputEvent> {
    match msg {
        WM_APP_KEY => {
            let key = vk_to_key(u16::try_from(wparam).ok()?)?;
            Some(InputEvent::Key {
                key,
                down: lparam != 0,
            })
        }
        WM_APP_MOUSE => {
            let button = match wparam {
                MOUSE_LEFT => MouseButton::Left,
                MOUSE_RIGHT => MouseButton::Right,
                MOUSE_MIDDLE => MouseButton::Middle,
                MOUSE_X1 => MouseButton::X1,
                MOUSE_X2 => MouseButton::X2,
                MOUSE_WHEEL => return Some(InputEvent::Wheel(i16::try_from(lparam).ok()?)),
                _ => return None,
            };
            Some(InputEvent::Key {
                key: Key::Mouse(button),
                down: lparam != 0,
            })
        }
        _ => None,
    }
}

/// Maps a Windows virtual-key code to a platform-neutral [`Key`].
pub fn vk_to_key(vk: u16) -> Option<Key> {
    let key = match vk {
        0x30..=0x39 | 0x41..=0x5A => Key::Char(char::from(u8::try_from(vk).ok()?)),
        0x70..=0x87 => Key::F(u8::try_from(vk - 0x70 + 1).ok()?),
        0x60..=0x69 => Key::Numpad(u8::try_from(vk - 0x60).ok()?),
        0x20 => Key::Space,
        0x09 => Key::Tab,
        0x0D => Key::Enter,
        0x1B => Key::Escape,
        0x08 => Key::Backspace,
        0x2D => Key::Insert,
        0x2E => Key::Delete,
        0x24 => Key::Home,
        0x23 => Key::End,
        0x21 => Key::PageUp,
        0x22 => Key::PageDown,
        0x25 => Key::Left,
        0x26 => Key::Up,
        0x27 => Key::Right,
        0x28 => Key::Down,
        0x14 => Key::CapsLock,
        0x10 | 0xA0 | 0xA1 => Key::Shift,
        0x11 | 0xA2 | 0xA3 => Key::Ctrl,
        0x12 | 0xA4 | 0xA5 => Key::Alt,
        0x5B | 0x5C => Key::Win,
        _ => return None,
    };
    Some(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_common_virtual_keys() {
        assert_eq!(vk_to_key(0x31), Some(Key::Char('1')));
        assert_eq!(vk_to_key(0x46), Some(Key::Char('F')));
        assert_eq!(vk_to_key(0x77), Some(Key::F(8)));
        assert_eq!(vk_to_key(0x87), Some(Key::F(24)));
        assert_eq!(vk_to_key(0x60), Some(Key::Numpad(0)));
        assert_eq!(vk_to_key(0xA2), Some(Key::Ctrl), "left ctrl");
        assert_eq!(vk_to_key(0xA1), Some(Key::Shift), "right shift");
        assert_eq!(vk_to_key(0xFF), None);
    }

    #[test]
    fn decodes_posted_messages() {
        assert_eq!(
            decode(WM_APP_KEY, 0x77, 1),
            Some(InputEvent::Key {
                key: Key::F(8),
                down: true
            })
        );
        assert_eq!(
            decode(WM_APP_MOUSE, MOUSE_RIGHT, 0),
            Some(InputEvent::Key {
                key: Key::Mouse(MouseButton::Right),
                down: false
            })
        );
        assert_eq!(
            decode(WM_APP_MOUSE, MOUSE_WHEEL, -120),
            Some(InputEvent::Wheel(-120))
        );
        assert_eq!(decode(WM_APP_MOUSE, 99, 1), None);
        assert_eq!(decode(WM_APP + 50, 0, 0), None);
    }
}
