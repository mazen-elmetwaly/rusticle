//! Monitor lookup and centring.

use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint,
};

/// Full bounds of the primary monitor, in physical pixels (the process is
/// per-monitor DPI aware).
pub fn primary_monitor_rect() -> anyhow::Result<RECT> {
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
    Ok(info.rcMonitor)
}

/// Top-left corner that centres a `width` x `height` box on `rect`.
pub fn centered_origin(rect: &RECT, width: u32, height: u32) -> (i32, i32) {
    let w = i64::from(width);
    let h = i64::from(height);
    let cx = (i64::from(rect.left) + i64::from(rect.right)) / 2;
    let cy = (i64::from(rect.top) + i64::from(rect.bottom)) / 2;
    let clamp = |v: i64| i32::try_from(v).unwrap_or(if v < 0 { i32::MIN } else { i32::MAX });
    (clamp(cx - w / 2), clamp(cy - h / 2))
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
        assert_eq!(centered_origin(&rect(0, 0, 1920, 1080), 24, 24), (948, 528));
    }

    #[test]
    fn centres_on_secondary_monitor_left_of_primary() {
        assert_eq!(
            centered_origin(&rect(-2560, 0, 0, 1440), 24, 24),
            (-1292, 708)
        );
    }
}
