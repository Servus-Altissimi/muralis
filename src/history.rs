//! The log of what was shown: time, output, category, source and stored file per line.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::apply::Applied;
use crate::dirs;

fn log_path() -> PathBuf {
    dirs::state().join("history.log")
}

/// Best effort: a log that cannot be written never fails the run.
pub fn append(category: &str, applied: &[Applied]) {
    let path = log_path();
    let or_dash = |s: &str| if s.is_empty() { "-".to_string() } else { s.to_string() };
    let (time, category) = (date("+%Y-%m-%d %H:%M:%S"), or_dash(category));
    let lines: String = applied
        .iter()
        .map(|a| format!("{time}\t{}\t{category}\t{}\t{}\n", a.output, a.url, or_dash(&a.stored)))
        .collect();
    let written = std::fs::create_dir_all(dirs::state())
        .and_then(|()| std::fs::OpenOptions::new().create(true).append(true).open(&path))
        .and_then(|mut f| f.write_all(lines.as_bytes()));
    match written {
        Ok(()) => println!("History appended to {}", path.display()),
        Err(e) => eprintln!("history: write {} failed: {e}", path.display()),
    }
}

/// Where a stored image came from, by its newest line in the log.
pub fn url_of(path: &Path) -> Option<String> {
    source(&std::fs::read_to_string(log_path()).ok()?, path)
}

fn source(log: &str, path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?;
    log.lines().rev().find_map(|line| {
        let cols: Vec<&str> = line.split('\t').collect();
        let &[_, _, _, url, stored, ..] = cols.as_slice() else { return None };
        (stored.ends_with(name) && url.starts_with("http")).then(|| url.to_string())
    })
}

/// A stamp for file names, which sorts by age.
pub fn file_stamp() -> String {
    date("+%Y%m%d-%H%M%S")
}

/// The local hour, 0 to 23.
pub fn current_hour() -> u8 {
    date("+%H").parse().unwrap_or(((unix_time() / 3600) % 24) as u8)
}

/// Local time by `date`, the seconds since 1970 when there is no `date`.
fn date(format: &str) -> String {
    let out = Command::new("date").arg(format).output();
    let text = out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    if text.is_empty() { format!("@{}", unix_time()) } else { text }
}

fn unix_time() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_source_wins() {
        let log =
            "t\tA\tc\thttps://old\t/x/1.jpg\nt\tA\tc\thttps://new\t/x/1.jpg\nt\tA\tc\tfile:///x/1.jpg\t/x/1.jpg\nshort";
        assert_eq!(source(log, Path::new("/y/1.jpg")).as_deref(), Some("https://new"));
        assert_eq!(source(log, Path::new("/x/2.jpg")), None);
    }
}
