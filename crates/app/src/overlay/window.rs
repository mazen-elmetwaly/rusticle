//! The layered, click-through, topmost crosshair window (PLAN.md §7).
//!
//! Every Win32 handle is owned by a small RAII type that frees it on drop.

use std::time::Instant;

use anyhow::Context as _;
use rusticle_core::render::Rendered;
use windows::Win32::Foundation::{
    COLORREF, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT, SIZE, WAIT_TIMEOUT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, HBITMAP, HDC,
    HGDIOBJ, SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::INFINITE;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, HWND_TOPMOST,
    IsWindowVisible, MB_ICONERROR, MB_OK, MSG, MessageBoxW, MsgWaitForMultipleObjects, PM_REMOVE,
    PeekMessageW, PostMessageW, PostQuitMessage, QS_ALLINPUT, RegisterClassW, SW_HIDE,
    SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SetTimer,
    SetWindowDisplayAffinity, SetWindowPos, ShowWindow, TranslateMessage, ULW_ALPHA,
    UnregisterClassW, UpdateLayeredWindow, WDA_EXCLUDEFROMCAPTURE, WDA_NONE, WM_APP, WM_DESTROY,
    WM_DISPLAYCHANGE, WM_DPICHANGED, WM_QUIT, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::{Error, HSTRING, PCWSTR, w};

/// The crosshair bitmap type the window displays.
type Pixmap = Rendered;

const CLASS_NAME: PCWSTR = w!("RusticleOverlay");

/// Posted to the window when the display layout or DPI changed (resolution,
/// scaling, monitor plugged or unplugged). The loop routes it to the overlay.
pub const WM_APP_DISPLAY: u32 = WM_APP + 4;

/// Timer that re-asserts `HWND_TOPMOST` (PLAN.md §7 step 6).
const TOPMOST_TIMER: usize = 1;
const TOPMOST_INTERVAL_MS: u32 = 2000;

/// Opts the process into per-monitor v2 DPI awareness, so coordinates are
/// physical pixels and Windows never bitmap-stretches the crosshair.
pub fn enable_per_monitor_dpi() {
    // SAFETY: takes a constant context value, no pointers.
    // An error only means awareness was already set (e.g. by a manifest),
    // which is fine, so it is deliberately ignored.
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

/// Shows a modal error box. Used when overlay mode cannot start.
pub fn show_error(message: &str) {
    let text = HSTRING::from(message);
    // SAFETY: both strings are valid, NUL-terminated and outlive the call.
    unsafe { MessageBoxW(None, &text, w!("Rusticle"), MB_OK | MB_ICONERROR) };
}

/// Ends the event loop (posts `WM_QUIT`).
pub fn quit() {
    // SAFETY: no arguments besides the exit code.
    unsafe { PostQuitMessage(0) };
}

/// Why the event loop woke up.
pub enum Wake {
    /// `handles[i]` was signalled.
    Handle(usize),
    /// The deadline set by the callback passed.
    Deadline,
    /// One of our own `WM_APP..` messages (e.g. from the input hooks).
    App {
        msg: u32,
        wparam: usize,
        lparam: isize,
    },
    /// A batch of window messages was just handled (tray menu clicks are
    /// delivered this way).
    MessagesHandled,
}

/// Pumps window messages until `WM_QUIT`, and calls `on_wake` when one of
/// `handles` is signalled, an app message arrives, or the optional deadline
/// (which `on_wake` may set) passes. The thread sleeps in
/// `MsgWaitForMultipleObjects` in between, so idle CPU is zero and nothing polls.
pub fn run_event_loop(
    handles: &[HANDLE],
    mut on_wake: impl FnMut(Wake, &mut Option<Instant>),
) -> anyhow::Result<()> {
    let count = u32::try_from(handles.len())?;
    let mut deadline: Option<Instant> = None;
    let mut msg = MSG::default();
    loop {
        let timeout = deadline.map_or(INFINITE, |d| {
            let ms = d.saturating_duration_since(Instant::now()).as_millis();
            u32::try_from(ms).unwrap_or(INFINITE - 1)
        });
        // SAFETY: `handles` are live kernel handles owned by the caller for
        // the whole loop.
        let woke = unsafe { MsgWaitForMultipleObjects(Some(handles), false, timeout, QS_ALLINPUT) };
        if woke == WAIT_TIMEOUT {
            deadline = None;
            on_wake(Wake::Deadline, &mut deadline);
        } else if woke.0 < count {
            on_wake(Wake::Handle(woke.0 as usize), &mut deadline);
        } else if woke.0 == count {
            // SAFETY: `msg` is a valid, writable MSG for each call.
            while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
                if msg.message == WM_QUIT {
                    return Ok(());
                }
                if (WM_APP..0xC000).contains(&msg.message) {
                    on_wake(
                        Wake::App {
                            msg: msg.message,
                            wparam: msg.wParam.0,
                            lparam: msg.lParam.0,
                        },
                        &mut deadline,
                    );
                    continue;
                }
                // SAFETY: `msg` was just filled in by PeekMessageW.
                unsafe {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            on_wake(Wake::MessagesHandled, &mut deadline);
        } else {
            return Err(Error::from_thread()).context("MsgWaitForMultipleObjects");
        }
    }
}

/// Other topmost windows (or a game going fullscreen) can push us down;
/// this puts the window back on top without moving, sizing or activating it.
fn keep_topmost(hwnd: HWND) {
    // SAFETY: `hwnd` is our live window (this runs from its own wndproc).
    if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
        return;
    }
    // SAFETY: as above; HWND_TOPMOST is a documented sentinel value.
    let _ = unsafe {
        SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
        )
    };
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_DESTROY => {
            // SAFETY: no arguments besides the exit code.
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        // Sent (not posted) by Windows, so forward them to the message loop
        // as one of our own messages; the overlay re-centres and redraws.
        // Returning 0 for WM_DPICHANGED skips the default resize: we size
        // the window ourselves.
        WM_DISPLAYCHANGE | WM_DPICHANGED => {
            // SAFETY: posts to our own live window; no pointers.
            let _ = unsafe { PostMessageW(Some(hwnd), WM_APP_DISPLAY, WPARAM(0), LPARAM(0)) };
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == TOPMOST_TIMER => {
            keep_topmost(hwnd);
            LRESULT(0)
        }
        // SAFETY: forwards the exact arguments Windows gave us.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// Registered window class; unregistered on drop.
struct WindowClass {
    hinstance: HINSTANCE,
}

impl WindowClass {
    fn register() -> anyhow::Result<Self> {
        // SAFETY: `None` asks for the current exe's module handle; nothing is borrowed.
        let hinstance: HINSTANCE = unsafe { GetModuleHandleW(None) }
            .context("GetModuleHandleW")?
            .into();
        let class = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: hinstance,
            lpszClassName: CLASS_NAME,
            ..Default::default()
        };
        // SAFETY: `class` is fully initialised and outlives the call;
        // CLASS_NAME is a static string.
        if unsafe { RegisterClassW(&class) } == 0 {
            return Err(Error::from_thread()).context("RegisterClassW");
        }
        Ok(Self { hinstance })
    }
}

impl Drop for WindowClass {
    fn drop(&mut self) {
        // SAFETY: the class was registered by `register`; its only window is
        // destroyed first because `OverlayWindow::drop` runs before its fields drop.
        let _ = unsafe { UnregisterClassW(CLASS_NAME, Some(self.hinstance)) };
    }
}

/// The crosshair window. Destroyed on drop.
pub struct OverlayWindow {
    hwnd: HWND,
    _class: WindowClass,
}

impl OverlayWindow {
    pub fn create() -> anyhow::Result<Self> {
        let class = WindowClass::register()?;
        // SAFETY: the class is registered; all pointers are static strings or None.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_TOPMOST
                    | WS_EX_TOOLWINDOW
                    | WS_EX_NOACTIVATE,
                CLASS_NAME,
                w!("Rusticle"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(class.hinstance),
                None,
            )
        }
        .context("CreateWindowExW")?;
        // SAFETY: `hwnd` is the window just created; no timer callback (the
        // WM_TIMER message goes to wndproc). DestroyWindow kills the timer.
        if unsafe { SetTimer(Some(hwnd), TOPMOST_TIMER, TOPMOST_INTERVAL_MS, None) } == 0 {
            log::warn!("topmost keep-alive timer not started");
        }
        Ok(Self {
            hwnd,
            _class: class,
        })
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    /// Hides the crosshair from screen capture, recordings and streams
    /// (PLAN.md §4.5). Needs Windows 10 2004+; on older builds it fails and
    /// the error is returned (capture then still shows the crosshair).
    pub fn set_exclude_from_capture(&self, exclude: bool) -> anyhow::Result<()> {
        let affinity = if exclude {
            WDA_EXCLUDEFROMCAPTURE
        } else {
            WDA_NONE
        };
        // SAFETY: self.hwnd is a live top-level window owned by this process.
        unsafe { SetWindowDisplayAffinity(self.hwnd, affinity) }.context("SetWindowDisplayAffinity")
    }

    /// Shows (without activating) or hides the window.
    pub fn set_visible(&self, visible: bool) {
        let cmd = if visible { SW_SHOWNOACTIVATE } else { SW_HIDE };
        // SAFETY: `self.hwnd` is a live window owned by `self`.
        let _ = unsafe { ShowWindow(self.hwnd, cmd) };
    }

    /// Shows a cached bitmap with its top-left corner at (`x`, `y`). The
    /// window becomes exactly the bitmap's size. Visibility is unchanged.
    /// This is the whole cost of a weapon switch: one `UpdateLayeredWindow`.
    pub fn show_bitmap(&self, bitmap: &CachedBitmap, x: i32, y: i32) -> anyhow::Result<()> {
        let dst = POINT { x, y };
        let size = SIZE {
            cx: bitmap.width,
            cy: bitmap.height,
        };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        // SAFETY: the window and the bitmap's DC are live (owned by `self` and
        // `bitmap`); every pointer refers to a local that outlives the call.
        // A null destination DC means "use the screen's default palette".
        unsafe {
            UpdateLayeredWindow(
                self.hwnd,
                None,
                Some(&raw const dst),
                Some(&raw const size),
                Some(bitmap.dc.0),
                Some(&raw const src),
                COLORREF(0),
                Some(&raw const blend),
                ULW_ALPHA,
            )
        }
        .context("UpdateLayeredWindow")?;
        Ok(())
    }
}

impl Drop for OverlayWindow {
    fn drop(&mut self) {
        // SAFETY: `self.hwnd` was created by `create` and is destroyed once, here.
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}

/// A rendered crosshair turned into GDI objects once: a DIB section already
/// selected into its own memory DC, ready for `UpdateLayeredWindow`.
/// Field order is the drop order: deselect, delete the DIB, delete the DC.
pub struct CachedBitmap {
    _selection: Selection,
    _dib: DibSection,
    dc: MemoryDc,
    width: i32,
    height: i32,
}

impl CachedBitmap {
    pub fn new(pixmap: &Pixmap) -> anyhow::Result<Self> {
        let width = i32::try_from(pixmap.width)?;
        let height = i32::try_from(pixmap.height)?;
        let expected = usize::try_from(u64::from(pixmap.width) * u64::from(pixmap.height) * 4)?;
        anyhow::ensure!(
            pixmap.bgra.len() == expected,
            "pixmap buffer has wrong size"
        );
        let dc = MemoryDc::for_screen()?;
        let dib = DibSection::from_pixmap(&dc, pixmap, width, height)?;
        let selection = Selection::select(&dc, dib.0.into());
        Ok(Self {
            _selection: selection,
            _dib: dib,
            dc,
            width,
            height,
        })
    }

    pub fn width(&self) -> u32 {
        self.width.unsigned_abs()
    }

    pub fn height(&self) -> u32 {
        self.height.unsigned_abs()
    }
}

/// A memory DC; deleted on drop.
struct MemoryDc(HDC);

impl MemoryDc {
    /// A memory DC compatible with the screen.
    fn for_screen() -> anyhow::Result<Self> {
        // SAFETY: `None` = compatible with the application's current screen.
        let hdc = unsafe { CreateCompatibleDC(None) };
        anyhow::ensure!(!hdc.is_invalid(), "CreateCompatibleDC failed");
        Ok(Self(hdc))
    }
}

impl Drop for MemoryDc {
    fn drop(&mut self) {
        // SAFETY: the DC was created by CreateCompatibleDC and is deleted once.
        let _ = unsafe { DeleteDC(self.0) };
    }
}

/// A 32-bit top-down DIB section holding a copy of a pixmap; deleted on drop.
struct DibSection(HBITMAP);

impl DibSection {
    fn from_pixmap(
        dc: &MemoryDc,
        pixmap: &Pixmap,
        width: i32,
        height: i32,
    ) -> anyhow::Result<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: u32::try_from(size_of::<BITMAPINFOHEADER>())?,
                biWidth: width,
                biHeight: -height, // negative = top-down rows
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = core::ptr::null_mut();
        // SAFETY: `info` describes a valid 32 bpp DIB; `bits` is a valid out-pointer.
        let bitmap =
            unsafe { CreateDIBSection(Some(dc.0), &info, DIB_RGB_COLORS, &mut bits, None, 0) }
                .context("CreateDIBSection")?;
        let dib = Self(bitmap);
        anyhow::ensure!(!bits.is_null(), "CreateDIBSection returned no pixel buffer");
        // SAFETY: the DIB buffer is width*height*4 bytes, which equals
        // `pixmap.bgra.len()` (checked by the caller), and the two buffers don't overlap.
        unsafe {
            core::ptr::copy_nonoverlapping(
                pixmap.bgra.as_ptr(),
                bits.cast::<u8>(),
                pixmap.bgra.len(),
            );
        }
        Ok(dib)
    }
}

impl Drop for DibSection {
    fn drop(&mut self) {
        // SAFETY: the bitmap is no longer selected into a DC (the `Selection`
        // field of `CachedBitmap` is dropped first) and is deleted once.
        let _ = unsafe { DeleteObject(self.0.into()) };
    }
}

/// Selects a GDI object into a DC and restores the previous one on drop.
struct Selection {
    dc: HDC,
    previous: HGDIOBJ,
}

impl Selection {
    fn select(dc: &MemoryDc, object: HGDIOBJ) -> Self {
        // SAFETY: both the DC and the object are live for this guard's lifetime.
        let previous = unsafe { SelectObject(dc.0, object) };
        Self { dc: dc.0, previous }
    }
}

impl Drop for Selection {
    fn drop(&mut self) {
        // SAFETY: restores the object that was selected before `select`.
        unsafe { SelectObject(self.dc, self.previous) };
    }
}
