---
name: win32-overlay
description: Use when changing Rusticle's crosshair window (crates/app/src/overlay/window.rs, monitor.rs, reload.rs, mod.rs), its message loop, DPI or multi-monitor handling, capture hiding, or anything that could raise overlay-mode RAM/CPU. Covers the layered click-through window recipe, the zero-CPU loop and the checks to run after a change.
---

# Rusticle overlay window

PLAN.md §7 is the recipe and §3 the safety rules; this skill is how they are
built and what breaks easily. Read PLAN.md first if they disagree.

## The window

- Process: `SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2)` before any window.
- `CreateWindowExW` with `WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST |
  WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE` and `WS_POPUP`. `TRANSPARENT` + `LAYERED`
  is what makes it click-through; `TOOLWINDOW` keeps it out of Alt+Tab and the
  taskbar; `NOACTIVATE` stops it stealing focus from the game.
- The window is only as big as the crosshair bitmap, centred on the chosen
  monitor plus the profile offset. Never make it full-screen: a full-screen
  layered window costs RAM and can trip fullscreen detection.
- Draw: `core::render` → 32-bit premultiplied DIB section → `UpdateLayeredWindow`
  with `ULW_ALPHA`. Each profile's bitmap is rendered once and cached, so a
  weapon switch is a single `UpdateLayeredWindow` (no re-rasterising).
- Hide with `ShowWindow(SW_HIDE)`, show with `SW_SHOWNOACTIVATE`.
- Topmost keep-alive: `SetTimer` (~2 s) → `SetWindowPos(HWND_TOPMOST, …,
  SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER)`.
- `WM_DISPLAYCHANGE` / `WM_DPICHANGED`: post `WM_APP_DISPLAY`, re-centre and
  re-render the cache. Return 0 for `WM_DPICHANGED` (we size it ourselves).
- "Hide from recordings": `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)`,
  `WDA_NONE` to undo. It's a display flag, not screen capture.

## The loop (why idle CPU is 0)

`MsgWaitForMultipleObjects(handles, QS_ALLINPUT, timeout)` then drain with
`PeekMessageW(PM_REMOVE)`. The handles are the settings-saved reload event
(named event, signalled after an atomic save) and a `DirWatch` on
`%APPDATA%\Rusticle` (debounced). The timeout is only for a pending debounced
reload, else `INFINITE`. No render loop, no polling, no `Sleep` loops.

## Rules that bite

- `unsafe` only under `crates/app/src/overlay/`, in small safe wrappers, each
  with a `// SAFETY:` comment. RAII wrapper for every handle (window class,
  DC, bitmap, hook, timer, mutex) with `Drop`.
- No `unwrap()`/`expect()` on runtime paths; `anyhow` with `.context("Api")`.
- Check Win32 signatures with winmd-api-search or Microsoft docs; the
  `windows` crate's `Option<HWND>`/`BOOL`/`Result` shapes change between
  versions, so match the version in Cargo.lock.
- The settings window (egui) is a separate process. Its DLLs (opengl32,
  comdlg32, imm32, dwmapi) are delay-loaded by `build.rs` so the overlay
  never maps them: don't call anything from them in overlay mode.
- Never: a handle to the game process, DLL injection, DirectX/Vulkan/OpenGL
  hooks, reading screen pixels. Exclusive fullscreen is handled only by the
  Fullscreen Checker (registry) or the planned Game Bar widget.

## Checking a change

On Linux: `cargo clippy --target x86_64-pc-windows-msvc -- -D warnings`
catches type errors in Windows code. On the user's Windows PC (release build):

```powershell
$p = Start-Process target\release\rusticle.exe -PassThru; Start-Sleep 3; $p.Refresh()
$c = $p.TotalProcessorTime.TotalMilliseconds; Start-Sleep 10; $p.Refresh()
[math]::Round($p.PrivateMemorySize64/1MB,2); $p.TotalProcessorTime.TotalMilliseconds - $c
```

Targets: < 10 MB private (it's about 1.2–2.3 MB), 0 ms CPU over 10 s idle.
Then the manual checks: crosshair centred, clicks pass through, not in
Alt+Tab, survives a resolution/DPI change, stays on top of a borderless game.
