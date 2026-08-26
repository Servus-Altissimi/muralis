//! Fetching images and profiling their colours.

use std::sync::Arc;

use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::color::{ColorProfile, color_profile};
use crate::source::UrlPair;

pub struct ImgInfo {
    pub url: String,
    pub profile: ColorProfile,
}

impl ImgInfo {
    fn new(url: String, img: &image::DynamicImage) -> Self {
        Self { url, profile: color_profile(img) }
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

pub async fn fetch_bytes(client: &reqwest::Client, url: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    Ok(client.get(url).send().await?.bytes().await?.to_vec())
}
