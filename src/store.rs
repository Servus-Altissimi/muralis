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
    let category = p.file_stem()?.to_str()?.rsplit('_').next()?;
    Some(category.to_string()).filter(|c| !c.is_empty() && c != "-")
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
