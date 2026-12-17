# Rusticle: rules for Claude Code

Lightweight Rust crosshair overlay for Windows. **PLAN.md is the source of truth.** If a skill, crate doc or idea conflicts with PLAN.md, follow PLAN.md and tell the user about the conflict. If something in PLAN.md is impossible or a bad idea, stop and explain; never quietly change the design.

## Safety / anti-cheat (PLAN.md §3, non-negotiable)
Never:
- open a handle to a game process, or read/write its memory
- inject DLLs or hook DirectX / Vulkan / OpenGL (no Present/SwapChain hooks, no third "hook" display mode)
- block, change, delay or **send** keyboard/mouse input (no macros, no automation)
- read screen pixels (no capture, no HUD detection)
- touch game files

Allowed:
- a separate transparent, click-through, topmost window
- passive `WH_KEYBOARD_LL` / `WH_MOUSE_LL` hooks that **always** call `CallNextHookEx` and never return non-zero; ignore injected events; callback only `PostMessageW`s (no I/O, alloc or locks)
- foreground exe name via `GetForegroundWindow` → `GetWindowThreadProcessId` → `QueryFullProcessImageNameW(PROCESS_QUERY_LIMITED_INFORMATION)`, cached and refreshed on `EVENT_SYSTEM_FOREGROUND`
- fullscreen only via Windows fullscreen optimizations (registry checker) and the official Xbox Game Bar widget

Never take a shortcut that breaks these rules, even when it looks like the easier fix.

## Coding rules (PLAN.md §11 + project rules)
- Target `x86_64-pc-windows-msvc`, Windows 10 1809+ / 11. UI language: English only.
- `unsafe` only in `crates/app/src/overlay/*`, wrapped in small safe functions with a `// SAFETY:` comment.
- No `unwrap()` / `expect()` in runtime paths. `anyhow` in the binary, `thiserror` in `core`. RAII wrappers for every Win32 handle.
- Only non-Rust code: the minimal C# Game Bar widget in `widget/` (show a PNG, listen for App Service messages, no logic).
- All decision logic lives in `core` (pure, no Win32); `app` only feeds it events.
- Only crates from PLAN.md §5; ask before adding any other. Justify every new crate in the commit message. Banned: Tauri, Electron, WebView2, wgpu in overlay mode, screen-capture crates, input-sending crates (`enigo`, `rdev` send, ...).
- Resource targets (§1): <10 MB RAM in overlay mode, ~0% idle CPU, <5 MB binary, <200 ms startup. No render loop, no polling where an event exists, nothing heavy in overlay mode.
- Check Win32/WinRT signatures with winmd-api-search or official Microsoft docs; don't guess.

## Workflow
- One phase at a time (PLAN.md §9). For each phase: list tasks → build → run `cargo fmt`, `cargo clippy -- -D warnings`, `cargo test` and show real output → tick PLAN.md boxes and commit → give a manual test checklist → **stop and wait for the user's OK**.
- TDD (superpowers test-driven-development) for `core` (config, render, presets, sharecode, switcher). The Win32/egui `app` layer is covered by manual checklists.
- systematic-debugging for any bug; verification-before-completion before saying anything is done.
- Follow rust-skills: coding-guidelines, m06-error-handling, m10-performance, m12-lifecycle.
- After a phase that taught something non-obvious, suggest a project skill (skill-creator), and ask before creating it. Candidates: win32-overlay (Phase 1), input-hooks (Phase 4), gamebar-widget (Phase 8).
