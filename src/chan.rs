//! Candidates from 4chan boards.

use std::collections::HashSet;
use std::sync::Arc;

use chan::Client;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::aspect::Aspect;
use crate::block::Rules;
use crate::rng::{make_seed, shuffle_vec};
use crate::source::{Source, UrlPair};

/// What was found on a board so far.
#[derive(Default)]
struct Found {
    land: Vec<UrlPair>,
    port: Vec<UrlPair>,
    seen: HashSet<String>,
}

impl Found {
    fn add(&mut self, att: &chan::Attachment, board: &str, aspect: &Aspect) {
        let full = att.url(board);
        if att.is_animated() || self.seen.contains(&full) {
            return;
        }
        let (w, h) = (att.width as u32, att.height as u32);
        let fits = [(aspect.is_landscape(w, h), &mut self.land), (aspect.is_portrait(w, h), &mut self.port)];
        for (_, list) in fits.into_iter().filter(|(fits, _)| *fits) {
            self.seen.insert(full.clone());
            list.push(UrlPair { full: full.clone(), thumb: att.thumbnail_url(board), source: Source::Chan });
        }
    }
}

const THREAD_CONCURRENCY: usize = 32;

pub async fn collect_chan(
    http: reqwest::Client,
    boards: Vec<String>,
    per_board_cap: usize,
    aspect: Aspect,
    rules: Arc<Rules>,
) -> (Vec<UrlPair>, Vec<UrlPair>) {
    let mut set = JoinSet::new();
    for b in boards {
        let http = http.clone();
        let rules = rules.clone();
        set.spawn(async move { collect_chan_board(http, b, per_board_cap, aspect, rules).await });
    }
    let mut land: Vec<UrlPair> = Vec::new();
    let mut port: Vec<UrlPair> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    while let Some(res) = set.join_next().await {
        let Ok((l, p)) = res else { continue };
        for u in l {
            if seen.insert(u.full.clone()) {
                land.push(u);
            }
        }
        for u in p {
            if seen.insert(u.full.clone()) {
                port.push(u);
            }
        }
    }
    (land, port)
}

async fn collect_chan_board(
    http: reqwest::Client,
    board: String,
    per_board_cap: usize,
    aspect: Aspect,
    rules: Arc<Rules>,
) -> (Vec<UrlPair>, Vec<UrlPair>) {
    let chan = Client::with_client(http);
    let mut found = Found::default();

    println!("Fetching /{}/ catalog...", board);
    let catalog = match chan.get_board_catalog(&board).await {
        Ok(c) => c,
        Err(e) => {
            eprintln!("/{}/ catalog fetch failed: {e}", board);
            return (found.land, found.port);
        }
    };
    let pages = catalog.pages();

    let blocked = |t: &chan::CatalogThread| {
        rules.thread_blocked(&board, t.no(), t.op.sub.as_deref().unwrap_or(""), t.op.com.as_deref().unwrap_or(""))
    };
    let mut blocked_count = 0usize;

    for page in pages {
        for t in &page.threads {
            if blocked(t) {
                blocked_count += 1;
                continue;
            }
            if let Some(att) = &t.op.attachment {
                found.add(att, &board, &aspect);
            }
            for post in &t.last_replies {
                if let Some(att) = &post.attachment {
                    found.add(att, &board, &aspect);
                }
            }
        }
    }
    if blocked_count > 0 {
        println!("/{}/ blocklist skipped {} threads", board, blocked_count);
    }
    println!("/{board}/ after catalog: {}L {}P", found.land.len(), found.port.len());

    // The catalog already holds the last replies, so short threads need no request.
    let total_threads = pages.iter().map(|p| p.threads.len()).sum::<usize>();
    let thread_nos: Vec<u64> = pages
        .iter()
        .flat_map(|p| &p.threads)
        .filter(|t| !blocked(t))
        .filter(|t| (t.op.replies.unwrap_or(0) as usize) > t.last_replies.len())
        .map(|t| t.no())
        .collect();
    println!(
        "/{}/ skipping {} fully-covered threads; fetching {}",
        board,
        total_threads - thread_nos.len() - blocked_count,
        thread_nos.len()
    );

    let sem = Arc::new(Semaphore::new(THREAD_CONCURRENCY));
    let mut set = JoinSet::new();
    for no in thread_nos {
        let (chan, sem, board) = (chan.clone(), sem.clone(), board.clone());
        set.spawn(async move {
            let _permit = sem.acquire_owned().await.ok()?;
            chan.get_full_thread(&board, no).await.ok()
        });
    }
    let mut fetched = 0;
    while let Some(res) = set.join_next().await {
        let Ok(Some(thread)) = res else { continue };
        for att in thread.posts.iter().filter_map(|p| p.attachment.as_ref()) {
            found.add(att, &board, &aspect);
        }
        fetched += 1;
    }
    let Found { mut land, mut port, .. } = found;
    println!("/{board}/ after {fetched} threads: {}L {}P", land.len(), port.len());

    if per_board_cap > 0 {
        let mut rng = make_seed();
        if land.len() > per_board_cap {
            shuffle_vec(&mut land, &mut rng);
            land.truncate(per_board_cap);
        }
        if port.len() > per_board_cap {
            shuffle_vec(&mut port, &mut rng);
            port.truncate(per_board_cap);
        }
        println!("/{}/ capped to {}L {}P", board, land.len(), port.len());
    }
    (land, port)
}
