//! Images from disk: one by name, or a roll of the favourites.

use std::path::{Path, PathBuf};

use crate::apply::{self, Applied, set_wallpapers};
use crate::aspect::connected_outputs;
use crate::config::{Config, load_config, pick_device};
use crate::image_info::{ImgInfo, profile_dir};
use crate::rng::{make_seed, shuffle_vec};
use crate::select::match_portraits;
use crate::{Result, history, store};

/// Roll from the favourites instead of the boards.
pub async fn roll(only: &[String]) -> Result<()> {
    let config = load_config();
    let (device_name, device) = pick_device(&config);
    println!("Using device profile: {device_name}");
    let Some(outputs) = apply::targets(&device, only) else { return Ok(()) };

    let dir = store::saved_dir();
    let mut pool = profile_dir(&dir).await.map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut rng = make_seed();
    shuffle_vec(&mut pool, &mut rng);
    let (land_imgs, port_imgs): (Vec<ImgInfo>, Vec<ImgInfo>) = pool.into_iter().partition(|i| i.landscape);
    println!("Saved: {} landscape, {} portrait images", land_imgs.len(), port_imgs.len());

    let need_land = outputs.iter().filter(|(_, l)| *l).count();
    let land_picks: Vec<&ImgInfo> = land_imgs.iter().take(need_land).collect();
    let need_port = outputs.len() - need_land;
    let port_picks = match_portraits(&land_picks, &port_imgs, need_port, &mut rng, &config.selection);

    let stamp = history::file_stamp();
    let (mut land, mut port) = (land_picks.iter(), port_picks.iter());
    let mut applied = Vec::new();
    for (output, is_land) in &outputs {
        let Some(info) = (if *is_land { land.next() } else { port.next() }) else {
            eprintln!("No saved wallpaper for {output}");
            continue;
        };
        let src = PathBuf::from(&info.url);
        println!("{output}: {}", src.display());
        let stored = if config.store.enabled { keep(&src, &stamp, output, "local")? } else { src.clone() };
        // The source URL keeps `block` working on the copy.
        let url = history::url_of(&src).unwrap_or_else(|| format!("file://{}", src.display()));
        applied.push(Applied { output: output.clone(), url, stored: stored.to_string_lossy().into_owned() });
    }
    if applied.is_empty() {
        eprintln!("No wallpapers to apply.");
        return Ok(());
    }
    set_wallpapers(&config, &device, "local", &applied)?;
    println!("Done!");
    Ok(())
}

/// Copy `src` into the store for `output`; `category` is for names that do not hold one.
fn keep(src: &Path, stamp: &str, output: &str, category: &str) -> Result<PathBuf> {
    let category = store::category(src).unwrap_or_else(|| category.into());
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("jpg");
    let dst = store::store_path(stamp, output, &category, ext);
    std::fs::create_dir_all(store::wallpapers_dir())?;
    std::fs::copy(src, &dst).map_err(|e| format!("copy to {}: {e}", dst.display()))?;
    Ok(dst)
}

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
