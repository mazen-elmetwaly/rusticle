//! Native file dialog for settings mode ("Choose PNG..."). Lives here because
//! all `unsafe` Win32 code stays under `overlay/` (CLAUDE.md).

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt as _;
use std::path::PathBuf;

use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
};
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_NOCHANGEDIR,
    OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::core::{PWSTR, w};

/// Longest path the dialog may return, in UTF-16 units.
const MAX_PATH_CHARS: usize = 4096;

/// Shows a modal "Open" dialog for PNG files and returns the chosen path, or
/// `None` if the user cancelled. Blocks the calling thread, so call it from a
/// worker thread (not the egui thread).
pub fn pick_png() -> Option<PathBuf> {
    let _com = ComApartment::init();
    let mut buffer = vec![0u16; MAX_PATH_CHARS];
    let mut ofn = OPENFILENAMEW {
        lStructSize: u32::try_from(size_of::<OPENFILENAMEW>()).ok()?,
        // Pairs of (label, pattern), ended by an empty pair.
        lpstrFilter: w!("PNG images (*.png)\0*.png\0\0"),
        lpstrFile: PWSTR(buffer.as_mut_ptr()),
        nMaxFile: u32::try_from(buffer.len()).ok()?,
        lpstrTitle: w!("Choose a crosshair image"),
        Flags: OFN_EXPLORER
            | OFN_FILEMUSTEXIST
            | OFN_PATHMUSTEXIST
            | OFN_HIDEREADONLY
            | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    // SAFETY: `ofn` is fully initialized with its size set; `buffer` outlives
    // the call and `nMaxFile` is its true length; the filter and title are
    // static NUL-terminated strings.
    if !unsafe { GetOpenFileNameW(&mut ofn) }.as_bool() {
        return None; // cancelled (or failed; nothing useful to report)
    }
    let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    Some(PathBuf::from(OsString::from_wide(&buffer[..len])))
}

/// COM must be initialized on the thread that shows shell dialogs.
struct ComApartment(bool);

impl ComApartment {
    fn init() -> Self {
        // SAFETY: called once on this thread; balanced by CoUninitialize in
        // Drop only when it succeeded.
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        Self(hr.is_ok())
    }
}

impl Drop for ComApartment {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: matches the successful CoInitializeEx on this thread.
            unsafe { CoUninitialize() };
        }
    }
}
