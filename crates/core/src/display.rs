//! Which monitor the crosshair goes on (PLAN.md §4.1 "Monitor").
//!
//! `config.monitor` is `"primary"` (default) or a GDI device name such as
//! `\\.\DISPLAY2`, as listed by the settings window.

/// `config.monitor` value meaning "the primary monitor".
pub const PRIMARY: &str = "primary";

/// What the picker needs to know about one attached monitor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorInfo<'a> {
    pub device: &'a str,
    pub primary: bool,
}

/// Index of the monitor to use. The configured monitor if it is attached;
/// otherwise (unplugged, or "primary") the primary monitor; otherwise the
/// first one. `None` only if no monitor is attached at all.
pub fn pick_monitor(wanted: &str, monitors: &[MonitorInfo<'_>]) -> Option<usize> {
    let named = (!wanted.is_empty() && !wanted.eq_ignore_ascii_case(PRIMARY))
        .then(|| {
            monitors
                .iter()
                .position(|m| m.device.eq_ignore_ascii_case(wanted))
        })
        .flatten();
    named
        .or_else(|| monitors.iter().position(|m| m.primary))
        .or_else(|| (!monitors.is_empty()).then_some(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(device: &str, primary: bool) -> MonitorInfo<'_> {
        MonitorInfo { device, primary }
    }

    const TWO: [MonitorInfo<'static>; 2] = [
        MonitorInfo {
            device: r"\\.\DISPLAY1",
            primary: false,
        },
        MonitorInfo {
            device: r"\\.\DISPLAY2",
            primary: true,
        },
    ];

    #[test]
    fn primary_picks_the_primary_monitor() {
        assert_eq!(pick_monitor(PRIMARY, &TWO), Some(1));
        assert_eq!(pick_monitor("", &TWO), Some(1), "empty means primary");
    }

    #[test]
    fn named_monitor_is_found_case_insensitively() {
        assert_eq!(pick_monitor(r"\\.\DISPLAY1", &TWO), Some(0));
        assert_eq!(pick_monitor(r"\\.\display1", &TWO), Some(0));
    }

    #[test]
    fn unplugged_monitor_falls_back_to_primary() {
        assert_eq!(pick_monitor(r"\\.\DISPLAY7", &TWO), Some(1));
    }

    #[test]
    fn no_primary_flag_falls_back_to_first() {
        let list = [m("A", false), m("B", false)];
        assert_eq!(pick_monitor(PRIMARY, &list), Some(0));
    }

    #[test]
    fn no_monitors_is_none() {
        assert_eq!(pick_monitor(PRIMARY, &[]), None);
    }
}
