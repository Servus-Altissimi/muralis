//! The blocklist: images, threads and words that are never picked.

use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::cli::BlockWhat;
use crate::{Result, dirs, history, store};

fn path() -> PathBuf {
    dirs::data().join("blocklist.txt")
}

/// What never to pick.
#[derive(Default)]
pub struct Rules {
    pub urls: HashSet<String>,
    /// Board and number; an empty board stands for any.
    threads: HashSet<(String, u64)>,
    /// In lower case.
    keywords: Vec<String>,
}

impl Rules {
    pub fn thread_blocked(&self, board: &str, no: u64, sub: &str, com: &str) -> bool {
        if self.threads.contains(&(board.to_string(), no)) || self.threads.contains(&(String::new(), no)) {
            return true;
        }
        let text = format!("{sub} {com}").to_lowercase();
        self.keywords.iter().any(|k| text.contains(k.as_str()))
    }
}

fn parse_thread_ref(s: &str) -> Option<(String, u64)> {
    let s = s.trim().trim_matches('/');
    if let Some((board, no)) = s.split_once('/') {
        return Some((board.trim().to_string(), no.trim().parse().ok()?));
    }
    Some((String::new(), s.parse().ok()?))
}

pub fn load() -> Rules {
    std::fs::read_to_string(path()).map(|text| parse(&text)).unwrap_or_default()
}

fn parse(text: &str) -> Rules {
    let mut rules = Rules::default();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        if line.starts_with("http://") || line.starts_with("https://") {
            rules.urls.insert(line.to_string());
        } else if let Some(t) = line.strip_prefix("thread:") {
            match parse_thread_ref(t) {
                Some(key) => {
                    rules.threads.insert(key);
                }
                None => eprintln!("blocklist: bad thread rule '{line}'"),
            }
        } else if let Some(k) = line.strip_prefix("keyword:") {
            let k = k.trim().to_lowercase();
            if !k.is_empty() {
                rules.keywords.push(k);
            }
        } else {
            eprintln!("blocklist: unrecognised rule '{line}'");
        }
    }
    rules
}

/// Append a rule; false when it is there already.
fn append(line: &str) -> std::io::Result<bool> {
    let existing = std::fs::read_to_string(path()).unwrap_or_default();
    if existing.lines().any(|l| l.trim() == line) {
        return Ok(false);
    }
    std::fs::create_dir_all(dirs::data())?;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path())?;
    writeln!(f, "{line}")?;
    Ok(true)
}

pub fn print() {
    match std::fs::read_to_string(path()) {
        Ok(s) if !s.trim().is_empty() => print!("{s}"),
        _ => println!("(blocklist empty: {})", path().display()),
    }
}

/// Block an image, a thread or a word. A stored image also leaves the store; a favourite stays.
pub fn add(what: &BlockWhat) -> Result<()> {
    let line = match what {
        BlockWhat::Thread { thread } => format!("thread:{}", thread.trim().trim_matches('/')),
        BlockWhat::Keyword { keyword } => format!("keyword:{}", keyword.trim()),
        BlockWhat::Image { path_or_url } if path_or_url.starts_with("http") => path_or_url.clone(),
        BlockWhat::Image { path_or_url } => {
            let path = std::fs::canonicalize(path_or_url).unwrap_or_else(|_| path_or_url.into());
            history::url_of(&path)
                .ok_or_else(|| format!("block: no history entry maps {} to a source URL", path.display()))?
        }
    };
    if append(&line).map_err(|e| format!("block: write failed: {e}"))? {
        println!("Blocked: {line}");
    } else {
        println!("Already blocked: {line}");
    }
    if let BlockWhat::Image { path_or_url } = what
        && let Ok(path) = std::fs::canonicalize(path_or_url)
        && path.starts_with(store::wallpapers_dir())
    {
        remove(&path);
    }
    Ok(())
}

fn remove(path: &Path) {
    match std::fs::remove_file(path) {
        Ok(()) => println!("Removed {}", path.display()),
        Err(e) => eprintln!("block: remove {} failed: {e}", path.display()),
    }
    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
        let _ = std::fs::remove_file(dirs::cache().join("thumbs").join(format!("{name}.png")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_block_threads() {
        let r = parse("# note\n\nhttps://a/b.jpg\nthread:wg/12\nthread:/34/\nkeyword: Phone \nnonsense");
        assert!(r.urls.contains("https://a/b.jpg"));
        assert!(r.thread_blocked("wg", 12, "", "") && !r.thread_blocked("w", 12, "", ""));
        assert!(r.thread_blocked("w", 34, "", ""));
        assert!(r.thread_blocked("w", 1, "PHONE wallpapers", ""));
        assert!(!r.thread_blocked("w", 1, "desktops", "only"));
    }
}
