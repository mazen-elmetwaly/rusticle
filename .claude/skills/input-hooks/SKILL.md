---
name: input-hooks
description: Use when touching Rusticle's keyboard/mouse hooks or foreground-game detection (crates/app/src/overlay/input.rs, foreground.rs) or the switcher that consumes them (crates/core/src/switcher*, keys.rs). Covers the passive-hook rules from PLAN.md §3/§7, the message flow and how to test without breaking anti-cheat safety.
---

# Rusticle input hooks

These rules are anti-cheat safety (PLAN.md §3), not style. Never trade them
for an easier fix.

## What the hooks may do

`WH_KEYBOARD_LL` and `WH_MOUSE_LL`, installed with `SetWindowsHookExW(…, None, 0)`
on the overlay's UI thread (which pumps messages). Each callback:

1. If `code == HC_ACTION`, read the `KBDLLHOOKSTRUCT` / `MSLLHOOKSTRUCT`.
2. Skip injected events: `LLKHF_INJECTED` / `LLMHF_INJECTED` set.
3. `PostMessageW` to the overlay window (`WM_APP_KEY` / `WM_APP_MOUSE`) with
   the vk or button code and down/up (or the wheel delta).
4. **Always** `return CallNextHookEx(None, code, wparam, lparam)`. Never
   return non-zero, never skip it: that would block input.

Nothing else in the callback: no allocation, I/O, logging, locks or
`Mutex`. Windows silently removes hooks that take too long
(LowLevelHooksTimeout), and the overlay would just stop reacting. The
target HWND is a `static AtomicUsize`. Mouse moves take a fast path straight
to `CallNextHookEx`.

Never: block, change, delay or send input (`SendInput`, `keybd_event`,
`enigo`, `rdev` send…), macros, or reading anything from the game process.

## Foreground game

`SetWinEventHook(EVENT_SYSTEM_FOREGROUND, …, WINEVENT_OUTOFCONTEXT |
WINEVENT_SKIPOWNPROCESS)` posts `WM_APP_FOREGROUND`. On that event only:
`GetForegroundWindow` → `GetWindowThreadProcessId` → find that PID's exe
name in a `CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS)` list, and cache it.
Never look it up per keypress. This opens **no handle to the game at all**,
which is stricter than PLAN.md's `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)`
route; keep it that way.

## Where the logic goes

Decoding stays in `app` (`InputEvent`), every decision (which profile for
which key, aim hold/toggle, "only in games", which exe counts) is in
`core::switcher`, pure and test-first (TDD). `app` feeds it events and
applies the result with one `UpdateLayeredWindow`.

## Testing

- `core`: unit tests for the switcher (`cargo test -p rusticle-core`).
- Windows build check from Linux: `cargo clippy --target x86_64-pc-windows-msvc -- -D warnings`.
- Manual, on the PC: slot keys switch only while the game's exe is in front
  (typing in Discord changes nothing); right-click hold/toggle; F8/F9/F10;
  keys still reach other apps normally; an `AutoHotkey`-style injected key
  does nothing; after 10 minutes of play the hooks still respond.
