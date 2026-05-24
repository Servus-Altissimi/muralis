//! Candidates from subreddits.

use std::collections::HashSet;

use tokio::task::JoinSet;

use crate::aspect::Aspect;
use crate::config::RedditCfg;
use crate::rng::{make_seed, shuffle_vec};
use crate::source::{Source, UrlPair};

#[derive(Default)]
pub struct RedditStats {
    pub seen_posts: usize,
    pub nsfw_skip: usize,
    pub no_preview: usize,
    pub low_res: usize,
    pub bad_aspect: usize,
}

async fn fetch_subreddit(
    http: reqwest::Client,
    cfg: RedditCfg,
    aspect: Aspect,
    sub: String,
) -> (String, Vec<(bool, UrlPair)>, RedditStats) {
    let url =
        format!("https://old.reddit.com/r/{}/{}.json?t={}&limit={}&raw_json=1", sub, cfg.listing, cfg.time, cfg.limit);
    let mut out = Vec::new();
    let mut st = RedditStats::default();
    let resp = match http.get(&url).header("User-Agent", &cfg.user_agent).send().await {
        Ok(r) => r,
        Err(e) => {
            eprintln!("reddit /r/{sub} fetch failed: {e}");
            return (sub, out, st);
        }
    };
    if !resp.status().is_success() {
        eprintln!("reddit /r/{sub}: HTTP {}", resp.status());
        return (sub, out, st);
    }
    let json: serde_json::Value = match resp.json().await {
        Ok(j) => j,
        Err(e) => {
            eprintln!("reddit /r/{sub} parse: {e}");
            return (sub, out, st);
        }
    };
    let empty = vec![];
    let children = json["data"]["children"].as_array().unwrap_or(&empty);
    let min_res = (cfg.min_resolution[0], cfg.min_resolution[1]);
    for c in children {
        st.seen_posts += 1;
        if let Some(entry) = process_reddit_post(&c["data"], cfg.allow_nsfw, min_res, &aspect, &mut st) {
            out.push(entry);
        }
    }
    if cfg.per_sub_cap > 0 && out.len() > cfg.per_sub_cap {
        let mut rng = make_seed();
        shuffle_vec(&mut out, &mut rng);
        out.truncate(cfg.per_sub_cap);
    }
    (sub, out, st)
}

pub async fn collect_reddit(http: reqwest::Client, cfg: RedditCfg, aspect: Aspect) -> (Vec<UrlPair>, Vec<UrlPair>) {
    let mut land = Vec::new();
    let mut port = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut set = JoinSet::new();
    for sub in cfg.subs.iter().cloned() {
        let http = http.clone();
        let cfg = cfg.clone();
        set.spawn(async move { fetch_subreddit(http, cfg, aspect, sub).await });
    }
    while let Some(res) = set.join_next().await {
        let Ok((sub, posts, st)) = res else { continue };
        let mut added_land = 0;
        let mut added_port = 0;
        let mut dup_local = 0;
        for (is_land, pair) in posts {
            if seen.contains(&pair.full) {
                dup_local += 1;
                continue;
            }
            seen.insert(pair.full.clone());
            if is_land {
                land.push(pair);
                added_land += 1;
            } else {
                port.push(pair);
                added_port += 1;
            }
        }
        println!(
            "reddit /r/{sub}: {} posts -> +{}L +{}P  (nsfw:{} no-preview:{} low-res:{} aspect/dim:{} dup:{})",
            st.seen_posts, added_land, added_port, st.nsfw_skip, st.no_preview, st.low_res, st.bad_aspect, dup_local,
        );
    }
    (land, port)
}

fn process_reddit_post(
    d: &serde_json::Value,
    allow_nsfw: bool,
    min_res: (u32, u32),
    aspect: &Aspect,
    st: &mut RedditStats,
) -> Option<(bool, UrlPair)> {
    if !allow_nsfw && d["over_18"].as_bool().unwrap_or(false) {
        st.nsfw_skip += 1;
        return None;
    }
    let preview = &d["preview"]["images"][0];
    let source = &preview["source"];
    let w = source["width"].as_u64().unwrap_or(0) as u32;
    let h = source["height"].as_u64().unwrap_or(0) as u32;
    if w == 0 || h == 0 {
        st.no_preview += 1;
        return None;
    }
    if w < min_res.0 || h < min_res.1 {
        st.low_res += 1;
        return None;
    }
    let is_land = aspect.is_landscape(w, h);
    let is_port = aspect.is_portrait(w, h);
    if !is_land && !is_port {
        st.bad_aspect += 1;
        return None;
    }

    let post_url = d["url"].as_str().unwrap_or("");
    let lower = post_url.to_lowercase();
    let direct_img =
        lower.ends_with(".jpg") || lower.ends_with(".jpeg") || lower.ends_with(".png") || lower.ends_with(".webp");
    let full = if direct_img {
        post_url.to_string()
    } else if let Some(s) = source["url"].as_str() {
        s.to_string()
    } else {
        st.no_preview += 1;
        return None;
    };
    let thumb = preview["resolutions"]
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(|r| r["url"].as_str())
        .map(String::from)
        .unwrap_or_else(|| full.clone());

    Some((is_land, UrlPair { full, thumb, source: Source::Reddit }))
}
