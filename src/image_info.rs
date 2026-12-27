//! Fetching images and profiling their colours.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::color::{ColorProfile, color_profile};
use crate::source::UrlPair;

pub struct ImgInfo {
    pub url: String, // a file path for saved wallpapers
    pub profile: ColorProfile,
    pub landscape: bool,
}

impl ImgInfo {
    fn new(url: String, img: &image::DynamicImage) -> Self {
        Self { url, profile: color_profile(img), landscape: img.width() >= img.height() }
    }
}

async fn fetch_info(client: &reqwest::Client, pair: UrlPair) -> Option<ImgInfo> {
    let bytes = client.get(&pair.thumb).send().await.ok()?.bytes().await.ok()?;
    let img = image::load_from_memory(&bytes).ok()?;
    Some(ImgInfo::new(pair.full, &img))
}

pub async fn fetch_all_info(client: reqwest::Client, pairs: Vec<UrlPair>, concurrency: usize) -> Vec<ImgInfo> {
    let sem = Arc::new(Semaphore::new(concurrency));
    let mut set = JoinSet::new();
    for pair in pairs {
        let client = client.clone();
        let sem = sem.clone();
        set.spawn(async move {
            let _permit = sem.acquire_owned().await.unwrap();
            fetch_info(&client, pair).await
        });
    }
    let mut out = Vec::new();
    while let Some(res) = set.join_next().await {
        if let Ok(Some(info)) = res {
            out.push(info);
        }
    }
    out
}

/// Profile every readable image in `dir`.
pub async fn profile_dir(dir: &Path) -> std::io::Result<Vec<ImgInfo>> {
    let paths: Vec<PathBuf> =
        std::fs::read_dir(dir)?.filter_map(|e| Some(e.ok()?.path())).filter(|p| p.is_file()).collect();
    // Full-size decodes are heavy on memory: one per core at most.
    let sem = Arc::new(Semaphore::new(std::thread::available_parallelism().map_or(4, |n| n.get())));
    let mut set = JoinSet::new();
    for path in paths {
        let sem = sem.clone();
        set.spawn(async move {
            let _permit = sem.acquire_owned().await.unwrap();
            tokio::task::spawn_blocking(move || profile_file(&path)).await.ok()?
        });
    }
    Ok(set.join_all().await.into_iter().flatten().collect())
}

fn profile_file(path: &Path) -> Option<ImgInfo> {
    let img = std::fs::read(path)
        .map_err(image::ImageError::from)
        .and_then(|bytes| image::load_from_memory(&bytes))
        .map_err(|e| eprintln!("{}: {e}", path.display()))
        .ok()?;
    Some(ImgInfo::new(path.to_string_lossy().into_owned(), &img))
}

pub async fn fetch_bytes(client: &reqwest::Client, url: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    Ok(client.get(url).send().await?.bytes().await?.to_vec())
}
