//! A roll: collect from the boards, profile the colours, pick a matching set and apply it.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tokio::task::JoinSet;

use crate::apply::{self, Applied, set_wallpapers};
use crate::aspect::Aspect;
use crate::balance::{balanced_truncate, source_split};
use crate::chan::collect_chan;
use crate::config::{CategoryCfg, Config, DeviceCfg, load_config, pick_device};
use crate::image_info::{ImgInfo, fetch_all_info, fetch_bytes};
use crate::reddit::collect_reddit;
use crate::rng::{make_seed, shuffle_vec, weighted_pick};
use crate::select::match_portraits;
use crate::source::UrlPair;
use crate::{Result, block, history, store};

/// Landscape and portrait candidates.
type Pools = (Vec<UrlPair>, Vec<UrlPair>);

pub async fn run(only: &[String], profile: Option<&str>) -> Result<()> {
    let mut config = load_config();
    let (device_name, device) = pick_device(&config);
    println!("Using device profile: {device_name}");
    let http = reqwest::Client::builder().user_agent("muralis/0.1.0").build()?;

    let Some(outputs) = apply::targets(&device, only) else { return Ok(()) };
    let need_land = outputs.iter().filter(|(_, l)| *l).count();
    let need_port = outputs.len() - need_land;

    let mut rng = make_seed();
    let category = pick_category(&config, profile, &mut rng)?;
    if let Some(c) = &category {
        config.chan.boards.extend(c.chan_boards.iter().cloned());
        config.reddit.subs.extend(c.reddit_subs.iter().cloned());
        config.reddit.allow_nsfw = c.allow_nsfw.unwrap_or(config.reddit.allow_nsfw);
    }
    let category = category.map(|c| c.name).unwrap_or_default();

    let (land_urls, port_urls) = collect(&config, &device, &http).await;
    println!("Combined pool: {} landscape, {} portrait URLs", land_urls.len(), port_urls.len());
    if (need_land > 0 && land_urls.is_empty()) || (need_port > 0 && port_urls.is_empty()) {
        eprintln!("Not enough URLs collected.");
        return Ok(());
    }
    let max = config.selection.pool_size;
    let land_urls = balanced_truncate(land_urls, max, &mut rng);
    let port_urls = balanced_truncate(port_urls, max, &mut rng);
    for (what, urls) in [("landscape", &land_urls), ("portrait", &port_urls)] {
        let (reddit, chan) = source_split(urls);
        println!("Balanced pool: {what} {} (reddit:{reddit} chan:{chan})", urls.len());
    }

    let concurrency = config.selection.thumbnail_concurrency;
    let (land_imgs, port_imgs) = tokio::join!(
        fetch_all_info(http.clone(), land_urls, concurrency),
        fetch_all_info(http.clone(), port_urls, concurrency)
    );
    println!("Profiled: {} landscape, {} portrait images", land_imgs.len(), port_imgs.len());
    if (need_land > 0 && land_imgs.is_empty()) || (need_port > 0 && port_imgs.is_empty()) {
        eprintln!("Failed to load any images.");
        return Ok(());
    }

    let land_picks = pick_vivid(&land_imgs, need_land, &mut rng);
    let port_picks = match_portraits(&land_picks, &port_imgs, need_port, &mut rng, &config.selection);
    let places = Places { config: &config, device: &device, category: &category, stamp: history::file_stamp() };
    let applied = download(&http, &places, &outputs, &land_picks, &port_picks).await;
    if applied.is_empty() {
        eprintln!("No wallpapers to apply.");
        return Ok(());
    }
    set_wallpapers(&config, &device, &category, &applied)?;
    if !config.store.enabled {
        for a in &applied {
            let _ = std::fs::remove_file(&a.stored);
        }
    }
    println!("Done!");
    // Requests still open in the background would keep the process alive.
    std::process::exit(0);
}

/// The category named `forced`, else a weighted random one of those active at this hour.
fn pick_category(config: &Config, forced: Option<&str>, rng: &mut u64) -> Result<Option<CategoryCfg>> {
    if let Some(want) = forced {
        let found = config.categories.iter().find(|c| c.name.eq_ignore_ascii_case(want)).ok_or_else(|| {
            let names: Vec<&str> = config.categories.iter().map(|c| c.name.as_str()).collect();
            format!("--profile '{want}' not in config; have: {}", names.join(", "))
        })?;
        println!("Profile forced: '{}'", found.name);
        return Ok(Some(found.clone()));
    }
    let hour = history::current_hour();
    let active: Vec<&CategoryCfg> = config.categories.iter().filter(|c| c.active_at_hour(hour)).collect();
    let weights: Vec<f64> = active.iter().map(|c| c.weight).collect();
    let picked = weighted_pick(&weights, rng).map(|i| active[i].clone());
    match &picked {
        Some(c) => println!("Category picked: '{}' (hour {hour}, {} candidates)", c.name, active.len()),
        None if config.categories.is_empty() => {}
        None => println!("No category active at hour {hour}; using base config only."),
    }
    Ok(picked)
}

/// Every candidate from 4chan and reddit, without duplicates and blocked images.
async fn collect(config: &Config, device: &DeviceCfg, http: &reqwest::Client) -> Pools {
    let aspect = Aspect::from_device(device);
    let rules = Arc::new(block::load());
    let chan = async {
        if !config.chan.enabled || config.chan.boards.is_empty() {
            return Pools::default();
        }
        let cap = config.chan.per_board_cap;
        collect_chan(http.clone(), config.chan.boards.clone(), cap, aspect, rules.clone()).await
    };
    let reddit = async {
        if !config.reddit.enabled || config.reddit.subs.is_empty() {
            return Pools::default();
        }
        println!("Fetching {} subreddit(s)...", config.reddit.subs.len());
        collect_reddit(http.clone(), config.reddit.clone(), aspect).await
    };
    let ((chan_land, chan_port), (reddit_land, reddit_port)) = tokio::join!(chan, reddit);

    let mut seen = HashSet::new();
    let mut fresh = |a: Vec<UrlPair>, b: Vec<UrlPair>| -> Vec<UrlPair> {
        a.into_iter().chain(b).filter(|p| !rules.urls.contains(&p.full) && seen.insert(p.full.clone())).collect()
    };
    (fresh(chan_land, reddit_land), fresh(chan_port, reddit_port))
}

/// `n` random images from the more vivid half.
fn pick_vivid<'a>(images: &'a [ImgInfo], n: usize, rng: &mut u64) -> Vec<&'a ImgInfo> {
    let mut sorted: Vec<&ImgInfo> = images.iter().collect();
    sorted.sort_by(|a, b| b.profile.vibrancy.total_cmp(&a.profile.vibrancy));
    sorted.truncate((sorted.len() / 2).max(12));
    shuffle_vec(&mut sorted, rng);
    sorted.truncate(n);
    sorted
}

/// Where downloads go: the store, or the device's temporary folder without one.
struct Places<'a> {
    config: &'a Config,
    device: &'a DeviceCfg,
    category: &'a str,
    stamp: String,
}

impl Places<'_> {
    fn path(&self, output: &str, i: usize, url: &str) -> PathBuf {
        let ext = url.rsplit('.').next().unwrap_or("jpg");
        if self.config.store.enabled {
            return store::store_path(&self.stamp, output, self.category, ext);
        }
        let name = format!("{}_{}_{i}.{ext}", self.device.temp_prefix, output.replace('-', "_"));
        Path::new(&self.device.temp_dir).join(name)
    }
}

/// Fetch the picks in full, one per output. An output whose download fails is left out.
async fn download(
    http: &reqwest::Client,
    places: &Places<'_>,
    outputs: &[(String, bool)],
    land: &[&ImgInfo],
    port: &[&ImgInfo],
) -> Vec<Applied> {
    if places.config.store.enabled
        && let Err(e) = std::fs::create_dir_all(store::wallpapers_dir())
    {
        eprintln!("store: create {} failed: {e}", store::wallpapers_dir().display());
    }
    let (mut land, mut port) = (land.iter(), port.iter());
    let mut set = JoinSet::new();
    for (i, (output, is_land)) in outputs.iter().enumerate() {
        let Some(info) = (if *is_land { land.next() } else { port.next() }) else {
            eprintln!("No wallpaper for {output}");
            continue;
        };
        let (http, url, output) = (http.clone(), info.url.clone(), output.clone());
        let path = places.path(&output, i, &url);
        set.spawn(async move {
            let bytes = fetch_bytes(&http, &url).await.ok()?;
            tokio::fs::write(&path, &bytes).await.ok()?;
            Some(Applied { output, url, stored: path.to_string_lossy().into_owned() })
        });
    }
    let mut applied = Vec::new();
    while let Some(done) = set.join_next().await {
        if let Ok(Some(a)) = done {
            println!("{}: {}", a.output, a.url.rsplit('/').next().unwrap_or("?"));
            applied.push(a);
        }
    }
    applied
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(text: &str) -> Config {
        toml::from_str(text).unwrap()
    }

    #[test]
    fn category_by_name() {
        let c = config("[[category]]\nname = \"Sky\"\n[[category]]\nname = \"sea\"\nweight = 0.0");
        let pick = |name| pick_category(&c, name, &mut 1).map(|c| c.map(|c| c.name));
        assert_eq!(pick(Some("sky")).unwrap().as_deref(), Some("Sky"));
        assert_eq!(pick(None).unwrap().as_deref(), Some("Sky"));
        assert!(pick(Some("nope")).is_err());
        assert!(pick_category(&config(""), None, &mut 1).unwrap().is_none());
    }
}
