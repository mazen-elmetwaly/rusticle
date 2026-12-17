//! Tiny rotating file logger for the `log` facade (PLAN.md §5, no extra
//! crate). Logs go to `%APPDATA%\Rusticle\logs\<name>.log`; when a file
//! passes `MAX_BYTES` it becomes `<name>.log.1` (one old file is kept).
//!
//! The logs folder is a subfolder on purpose: the overlay watches the
//! config folder (not recursively), so writing a log line never wakes it.
//!
//! The input hook callbacks never log (no I/O or locks there, PLAN.md §7).

use std::fs::{File, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

/// Size at which the log rotates.
const MAX_BYTES: u64 = 512 * 1024;

static LOGGER: OnceLock<FileLogger> = OnceLock::new();

struct FileLogger {
    path: PathBuf,
    max_bytes: u64,
    file: Mutex<Option<(File, u64)>>,
}

/// Starts logging to `dir\<name>.log`. Failure is not fatal: the app just
/// runs without a log. Also logs panics before the process aborts.
pub fn init(dir: &Path, name: &str) {
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let logger = LOGGER.get_or_init(|| FileLogger::new(dir.join(format!("{name}.log")), MAX_BYTES));
    if log::set_logger(logger).is_ok() {
        log::set_max_level(if cfg!(debug_assertions) {
            log::LevelFilter::Debug
        } else {
            log::LevelFilter::Info
        });
    }
    std::panic::set_hook(Box::new(|info| log::error!("panic: {info}")));
}

impl FileLogger {
    fn new(path: PathBuf, max_bytes: u64) -> Self {
        Self {
            path,
            max_bytes,
            file: Mutex::new(None),
        }
    }

    fn write_line(&self, line: &str) {
        let Ok(mut guard) = self.file.lock() else {
            return;
        };
        let incoming = line.len() as u64;
        if let Some((_, size)) = guard.as_ref()
            && size + incoming > self.max_bytes
        {
            *guard = None;
            rotate(&self.path);
        }
        if guard.is_none() {
            *guard = self.open();
        }
        if let Some((file, size)) = guard.as_mut()
            && file.write_all(line.as_bytes()).is_ok()
        {
            *size += incoming;
        }
    }

    /// Opens the log for appending, rotating first if it is already full.
    fn open(&self) -> Option<(File, u64)> {
        let existing = std::fs::metadata(&self.path).map_or(0, |m| m.len());
        if existing >= self.max_bytes {
            rotate(&self.path);
        }
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .ok()?;
        let size = file.metadata().map_or(0, |m| m.len());
        Some((file, size))
    }
}

/// `x.log` -> `x.log.1`, replacing an older `x.log.1`.
fn rotate(path: &Path) {
    let mut old = path.as_os_str().to_owned();
    old.push(".1");
    let _ = std::fs::remove_file(&old);
    let _ = std::fs::rename(path, &old);
}

impl log::Log for FileLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= log::max_level()
    }

    fn log(&self, record: &log::Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let line = format!(
            "{} {:<5} [{}] {}\n",
            utc_timestamp(now.as_secs(), now.subsec_millis()),
            record.level(),
            std::process::id(),
            record.args()
        );
        self.write_line(&line);
    }

    fn flush(&self) {
        if let Ok(mut guard) = self.file.lock()
            && let Some((file, _)) = guard.as_mut()
        {
            let _ = file.flush();
        }
    }
}

/// `YYYY-MM-DD HH:MM:SS.mmmZ` for a Unix time (UTC, no time-zone lookups).
fn utc_timestamp(secs: u64, millis: u32) -> String {
    let days = secs / 86_400;
    let rem = secs % 86_400;
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}.{millis:03}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// Days since 1970-01-01 -> (year, month, day). Howard Hinnant's algorithm.
fn civil_from_days(days: u64) -> (u64, u64, u64) {
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + u64::from(m <= 2);
    (y, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_known_instants() {
        assert_eq!(utc_timestamp(0, 0), "1970-01-01 00:00:00.000Z");
        // 2000-02-29 12:34:56 (leap day)
        assert_eq!(utc_timestamp(951_827_696, 7), "2000-02-29 12:34:56.007Z");
        // 2026-12-18 23:59:59
        assert_eq!(
            utc_timestamp(1_797_638_399, 999),
            "2026-12-18 23:59:59.999Z"
        );
    }

    #[test]
    fn rotates_when_full_and_keeps_one_old_file() {
        let dir = std::env::temp_dir().join(format!("rusticle-log-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("t.log");
        let logger = FileLogger::new(path.clone(), 30);
        logger.write_line("0123456789\n"); // 11
        logger.write_line("abcdefghij\n"); // 22
        logger.write_line("ABCDEFGHIJ\n"); // 33 > 30: rotate first
        let old = dir.join("t.log.1");
        assert_eq!(
            std::fs::read_to_string(&old).expect("old"),
            "0123456789\nabcdefghij\n"
        );
        assert_eq!(std::fs::read_to_string(&path).expect("new"), "ABCDEFGHIJ\n");
        for _ in 0..3 {
            logger.write_line("0123456789\n");
        }
        assert!(std::fs::metadata(&path).expect("new").len() <= 30);
        assert!(!dir.join("t.log.1.1").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn full_file_from_a_previous_run_is_rotated_on_open() {
        let dir = std::env::temp_dir().join(format!("rusticle-log2-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("t.log");
        std::fs::write(&path, "x".repeat(40)).expect("seed");
        FileLogger::new(path.clone(), 30).write_line("new\n");
        assert_eq!(std::fs::read_to_string(&path).expect("new"), "new\n");
        assert_eq!(
            std::fs::read_to_string(dir.join("t.log.1"))
                .expect("old")
                .len(),
            40
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
