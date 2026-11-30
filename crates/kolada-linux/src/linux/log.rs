//! Kolada's log on Linux: `kolada.log` in its data folder
//! (`~/.local/share/Kolada/kolada.log`), for what a person can send when
//! something doesn't work, such as Beam not reaching the server. One line
//! each, UTC time first. Never a note's words, a key or a code: what
//! happened, where to, and why. Kept small: past 256 KB it moves to
//! `kolada.log.1` (replacing the one before) and starts again.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// How big the log grows before it moves aside.
const MOST: u64 = 256 * 1024;

/// Where tests' lines go (none unless a test says): never a real data folder.
#[cfg(test)]
pub static TEST_FILE: Mutex<Option<PathBuf>> = Mutex::new(None);

/// The log's file, in Kolada's data folder.
pub fn file() -> Option<PathBuf> {
    #[cfg(test)]
    return TEST_FILE.lock().unwrap_or_else(|p| p.into_inner()).clone();
    #[cfg(not(test))]
    kolada_core::app_data_dir().map(|d| d.join("kolada.log"))
}

/// Adds a line to the log (best effort: a log that can't be written is
/// not an error of its own).
pub fn line(what: &str) {
    if let Some(f) = file() {
        write_to(&f, what, SystemTime::now());
    }
}

/// One line, at `at`, into `file`, moving a full log aside first.
pub fn write_to(file: &Path, what: &str, at: SystemTime) {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if std::fs::metadata(file).is_ok_and(|m| m.len() >= MOST) {
        let _ = std::fs::rename(file, file.with_extension("log.1"));
    }
    let text = what.replace(['\r', '\n'], " ");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
        let _ = writeln!(f, "{} {text}", utc(at));
    }
}

/// `2026-11-23T12:11:02Z`.
pub fn utc(at: SystemTime) -> String {
    let s = at.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let day = kolada_core::when::Day::from_number(s.div_euclid(86_400));
    let t = s.rem_euclid(86_400);
    format!("{}T{:02}:{:02}:{:02}Z", day.iso(), t / 3600, t / 60 % 60, t % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Each line says when (UTC) and what, on one line; past its size the
    /// log moves to `.log.1` and starts again.
    #[test]
    fn lines_say_when_and_what_and_the_log_stays_small() {
        let dir = std::env::temp_dir().join(format!("kolada-linux-log-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("kolada.log");
        let at = UNIX_EPOCH + Duration::from_secs(1_795_435_862);
        write_to(&file, "beam: can't reach sync.kolada.app\nsecond line", at);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "2026-11-23T12:11:02Z beam: can't reach sync.kolada.app second line\n");
        std::fs::write(&file, vec![b'x'; MOST as usize]).unwrap();
        write_to(&file, "after", at);
        assert_eq!(std::fs::metadata(file.with_extension("log.1")).unwrap().len(), MOST);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "2026-11-23T12:11:02Z after\n");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
