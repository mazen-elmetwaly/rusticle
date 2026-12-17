//! Monitor lookup, DPI scale and centring.

use rusticle_core::display::{MonitorInfo, pick_monitor};
use rusticle_core::render::SCALE_RANGE;
use windows::Win32::Foundation::{LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTOPRIMARY, MONITORINFO,
    MONITORINFOEXW, MonitorFromPoint,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;
use windows::core::BOOL;

/// A monitor's full bounds (physical pixels) and its DPI scale (1.0 = 96 DPI).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Monitor {
    pub rect: RECT,
    pub scale: f32,
}

/// The monitor named by `config.monitor` (PLAN.md §4.1). Falls back to the
/// primary monitor when it is "primary" or not connected (e.g. unplugged).
pub fn chosen(wanted: &str) -> anyhow::Result<Monitor> {
    let found = enumerate();
    let infos: Vec<MonitorInfo<'_>> = found
        .iter()
        .map(|(_, e, _)| MonitorInfo {
            device: &e.device,
            primary: e.primary,
        })
        .collect();
    match pick_monitor(wanted, &infos).and_then(|i| found.get(i)) {
        Some(&(handle, _, rect)) => Ok(Monitor {
            rect,
            scale: dpi_scale(handle),
        }),
        None => primary(),
    }
}

/// The primary monitor.
fn primary() -> anyhow::Result<Monitor> {
    // SAFETY: plain value arguments; (0,0) is always on the primary monitor
    // and MONITOR_DEFAULTTOPRIMARY guarantees a valid handle.
    let monitor = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
    let mut info = MONITORINFO {
        cbSize: u32::try_from(size_of::<MONITORINFO>())?,
        ..Default::default()
    };
    // SAFETY: `info` is a valid, writable MONITORINFO with cbSize set, and
    // lives for the whole call.
    if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        anyhow::bail!("GetMonitorInfoW failed");
    }
    Ok(Monitor {
        rect: info.rcMonitor,
        scale: dpi_scale(monitor),
    })
}

/// One entry of the settings window's monitor list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorEntry {
    /// GDI device name such as `\\.\DISPLAY1`; stored in `config.monitor`.
    pub device: String,
    pub width: i32,
    pub height: i32,
    pub primary: bool,
}

/// All monitors attached to the desktop, in system order.
pub fn list() -> Vec<MonitorEntry> {
    enumerate().into_iter().map(|(_, e, _)| e).collect()
}

fn enumerate() -> Vec<(HMONITOR, MonitorEntry, RECT)> {
    let mut found: Vec<HMONITOR> = Vec::new();
    // SAFETY: the callback only runs during this call and receives a pointer
    // to `found`, which is alive and not otherwise borrowed meanwhile.
    let _ = unsafe {
        EnumDisplayMonitors(
            None,
            None,
            Some(collect_monitor),
            LPARAM(&raw mut found as isize),
        )
    };
    found
        .into_iter()
        .filter_map(|h| entry(h).map(|(e, r)| (h, e, r)))
        .collect()
}

unsafe extern "system" fn collect_monitor(
    monitor: HMONITOR,
    _dc: HDC,
    _rect: *mut RECT,
    data: LPARAM,
) -> BOOL {
    // SAFETY: `data` is the `&mut Vec<HMONITOR>` passed by `list`, valid for
    // the duration of EnumDisplayMonitors and used by nothing else meanwhile.
    let found = unsafe { &mut *(data.0 as *mut Vec<HMONITOR>) };
    found.push(monitor);
    true.into()
}

fn entry(monitor: HMONITOR) -> Option<(MonitorEntry, RECT)> {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = u32::try_from(size_of::<MONITORINFOEXW>()).ok()?;
    // SAFETY: `info` is a writable MONITORINFOEXW whose cbSize tells the API
    // it may fill the device name; it lives for the whole call.
    let ok = unsafe { GetMonitorInfoW(monitor, (&raw mut info).cast::<MONITORINFO>()) };
    if !ok.as_bool() {
        return None;
    }
    let len = info.szDevice.iter().position(|&c| c == 0).unwrap_or(32);
    let r = info.monitorInfo.rcMonitor;
    let entry = MonitorEntry {
        device: String::from_utf16_lossy(&info.szDevice[..len]),
        width: r.right - r.left,
        height: r.bottom - r.top,
        primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
    };
    Some((entry, r))
}

/// Effective DPI / 96, clamped to what the renderer accepts. 1.0 on error.
fn dpi_scale(monitor: HMONITOR) -> f32 {
    let (mut x, mut y) = (0u32, 0u32);
    // SAFETY: `monitor` is a valid handle and both out-pointers are live locals.
    match unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y) } {
        Ok(()) => scale_from_dpi(x),
        Err(e) => {
            log::warn!("GetDpiForMonitor failed ({e}); using 100 % scale");
            1.0
        }
    }
}

fn scale_from_dpi(dpi: u32) -> f32 {
    (dpi as f32 / 96.0).clamp(*SCALE_RANGE.start(), *SCALE_RANGE.end())
}

/// Top-left corner that centres a `width` x `height` box on `rect`, then
/// moves it by `offset` pixels.
pub fn centered_origin(rect: &RECT, width: u32, height: u32, offset: [i32; 2]) -> (i32, i32) {
    let cx = (i64::from(rect.left) + i64::from(rect.right)) / 2;
    let cy = (i64::from(rect.top) + i64::from(rect.bottom)) / 2;
    let x = cx - i64::from(width) / 2 + i64::from(offset[0]);
    let y = cy - i64::from(height) / 2 + i64::from(offset[1]);
    let clamp = |v: i64| i32::try_from(v).unwrap_or(if v < 0 { i32::MIN } else { i32::MAX });
    (clamp(x), clamp(y))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn centres_on_1080p() {
        assert_eq!(
            centered_origin(&rect(0, 0, 1920, 1080), 24, 24, [0, 0]),
            (948, 528)
        );
    }

    #[test]
    fn centres_on_secondary_monitor_left_of_primary() {
        assert_eq!(
            centered_origin(&rect(-2560, 0, 0, 1440), 24, 24, [0, 0]),
            (-1292, 708)
        );
    }

    #[test]
    fn applies_offset() {
        assert_eq!(
            centered_origin(&rect(0, 0, 1920, 1080), 24, 24, [5, -3]),
            (953, 525)
        );
    }

    #[test]
    fn dpi_to_scale() {
        assert!((scale_from_dpi(96) - 1.0).abs() < f32::EPSILON);
        assert!((scale_from_dpi(120) - 1.25).abs() < f32::EPSILON);
        assert!((scale_from_dpi(192) - 2.0).abs() < f32::EPSILON);
        assert!(
            (scale_from_dpi(10) - 0.5).abs() < f32::EPSILON,
            "clamped low"
        );
    }
}
