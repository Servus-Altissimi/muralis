//! Images from disk.

use std::path::{Path, PathBuf};

use crate::apply::{Applied, set_wallpapers};
use crate::aspect::connected_outputs;
use crate::config::{Config, load_config, pick_device};
use crate::{Result, history, store};

/// Apply one image, by default to every output of its orientation.
pub fn apply(path: &str, only: Vec<String>) -> Result<()> {
    let config = load_config();
    let (device_name, device) = pick_device(&config);
    println!("Using device profile: {device_name}");

    let abs = std::fs::canonicalize(path).map_err(|e| format!("{path}: {e}"))?;
    let (w, h) = image::image_dimensions(&abs).map_err(|e| format!("{path}: {e}"))?;
    let targets = matching(&connected_outputs(&device), w >= h, only)?;
    let stored = in_store(&config, &abs, &targets[0]);

    let category = store::category(&abs).unwrap_or_else(|| "manual".into());
    let applied: Vec<Applied> = targets
        .into_iter()
        .map(|output| Applied {
            output,
            url: format!("file://{}", abs.display()),
            stored: stored.to_string_lossy().into_owned(),
        })
        .collect();
    set_wallpapers(&config, &device, &category, &applied)?;
    println!("Done!");
    Ok(())
}

/// The outputs an image goes on; never empty.
fn matching(all: &[(String, bool)], landscape: bool, only: Vec<String>) -> Result<Vec<String>> {
    if let Some(name) = only.iter().find(|name| !all.iter().any(|(o, _)| o == *name)) {
        let available: Vec<&str> = all.iter().map(|(o, _)| o.as_str()).collect();
        return Err(format!("--output '{name}' not connected; have: {}", available.join(", ")).into());
    }
    if !only.is_empty() {
        return Ok(only);
    }
    let mut targets: Vec<String> = all.iter().filter(|(_, l)| *l == landscape).map(|(o, _)| o.clone()).collect();
    if targets.is_empty() {
        eprintln!("No {} outputs connected; applying to all.", if landscape { "landscape" } else { "portrait" });
        targets.extend(all.iter().map(|(o, _)| o.clone()));
    }
    if targets.is_empty() { Err("no outputs at all; nothing to do".into()) } else { Ok(targets) }
}

/// The image itself when it is stored already, else a copy that is.
fn in_store(config: &Config, abs: &Path, output: &str) -> PathBuf {
    let stored = abs.starts_with(store::wallpapers_dir()) || abs.starts_with(store::saved_dir());
    if stored || !config.store.enabled {
        return abs.to_path_buf();
    }
    let ext = abs.extension().and_then(|e| e.to_str()).unwrap_or("jpg");
    let dst = store::store_path(&history::file_stamp(), output, "manual", ext);
    let copied = std::fs::create_dir_all(store::wallpapers_dir()).and_then(|()| std::fs::copy(abs, &dst));
    match copied {
        Ok(_) => dst,
        Err(e) => {
            eprintln!("store: copy failed: {e}");
            abs.to_path_buf()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outputs_by_orientation() {
        let all = [("A".to_string(), true), ("B".to_string(), false)];
        assert_eq!(matching(&all, true, vec![]).unwrap(), ["A"]);
        assert_eq!(matching(&all, false, vec![]).unwrap(), ["B"]);
        assert_eq!(matching(&all[..1], false, vec![]).unwrap(), ["A"]);
        assert_eq!(matching(&all, true, vec!["B".into()]).unwrap(), ["B"]);
        assert!(matching(&all, true, vec!["C".into()]).is_err());
        assert!(matching(&[], true, vec![]).is_err());
    }
}
