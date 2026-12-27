//! The images kept on disk: applied ones, pruned to the newest, and favourites, kept for good.

use std::path::{Path, PathBuf};

use crate::{Result, dirs};

pub fn wallpapers_dir() -> PathBuf {
    dirs::data().join("wallpapers")
}
pub fn saved_dir() -> PathBuf {
    dirs::data().join("saved")
}

/// `<stamp>_<output>_<category>.<ext>`; the stamp makes names sort by age.
pub fn store_path(stamp: &str, output: &str, category: &str, ext: &str) -> PathBuf {
    let clean = |s: &str| s.replace(['/', '\\', ' ', '\t'], "-");
    let cat = if category.is_empty() { "-".to_string() } else { clean(category) };
    wallpapers_dir().join(format!("{stamp}_{}_{cat}.{ext}", clean(output)))
}

/// The category in a name made by [store_path].
pub fn category(p: &Path) -> Option<String> {
    let (stamp, rest) = p.file_stem()?.to_str()?.split_once('_')?;
    let (_, category) = rest.rsplit_once('_')?;
    let stored = stamp.contains('-') && stamp.chars().all(|c| c.is_ascii_digit() || c == '-');
    (stored && !category.is_empty() && category != "-").then(|| category.to_string())
}

/// Delete the oldest applied images beyond `keep`.
pub fn prune(keep: usize) {
    let dir = wallpapers_dir();
    let Ok(rd) = std::fs::read_dir(&dir) else { return };
    let mut files: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_file()).collect();
    if files.len() <= keep {
        return;
    }
    files.sort();
    let excess = files.len() - keep;
    for p in files.into_iter().take(excess) {
        if let Err(e) = std::fs::remove_file(&p) {
            eprintln!("store: prune {} failed: {e}", p.display());
        }
    }
}

/// Copy an image into the favourites under its own name; the same name means it is there already.
pub fn fav(path: &str) -> Result<PathBuf> {
    let src = Path::new(path);
    if !src.is_file() {
        return Err(format!("fav: {path}: not a file").into());
    }
    let dir = saved_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    let name = src.file_name().ok_or_else(|| format!("{path}: no filename"))?;
    let dst = dir.join(name);
    if dst.exists() {
        return Ok(dst);
    }
    std::fs::copy(src, &dst).map_err(|e| format!("copy to {}: {e}", dst.display()))?;
    Ok(dst)
}

/// Delete a favourite; refuses anything outside their folder.
pub fn unfav(path: &str) -> Result<PathBuf> {
    let abs = std::fs::canonicalize(path).map_err(|e| format!("{path}: {e}"))?;
    let dir = std::fs::canonicalize(saved_dir()).map_err(|e| format!("{}: {e}", saved_dir().display()))?;
    if abs.parent() != Some(dir.as_path()) {
        return Err(format!("unfav: {path}: not in {}", dir.display()).into());
    }
    std::fs::remove_file(&abs).map_err(|e| format!("remove {}: {e}", abs.display()))?;
    Ok(abs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn category_needs_a_store_name() {
        assert_eq!(category(&store_path("20260826-181900", "DP-1", "sky", "jpg")).as_deref(), Some("sky"));
        assert_eq!(category(&store_path("20260826-181900", "DP-1", "", "jpg")), None);
        assert_eq!(category(Path::new("/x/holiday.jpg")), None);
        assert_eq!(category(Path::new("/x/my_cat_photo.jpg")), None);
    }
}
