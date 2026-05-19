//! A fair share for each source.

use crate::rng::shuffle_vec;
use crate::source::{Source, UrlPair};

pub fn source_split(v: &[UrlPair]) -> (usize, usize) {
    let r = v.iter().filter(|u| u.source == Source::Reddit).count();
    (r, v.len() - r)
}

/// Up to max URLs split fairly between Reddit and Chan. Each gets max/2
/// Surplus from one fills shortfall in the other. Result reshuffled to interleave sources.
pub fn balanced_truncate(urls: Vec<UrlPair>, max: usize, rng: &mut u64) -> Vec<UrlPair> {
    let (mut reddit, mut chan): (Vec<_>, Vec<_>) = urls.into_iter().partition(|u| u.source == Source::Reddit);
    shuffle_vec(&mut reddit, rng);
    shuffle_vec(&mut chan, rng);

    let half = max / 2;
    let reddit_first = reddit.len().min(half);
    let chan_first = chan.len().min(max - reddit_first);
    let remainder = max - reddit_first - chan_first;
    let reddit_extra = (reddit.len() - reddit_first).min(remainder);
    let reddit_take = reddit_first + reddit_extra;

    let mut out: Vec<UrlPair> = Vec::with_capacity(reddit_take + chan_first);
    out.extend(reddit.into_iter().take(reddit_take));
    out.extend(chan.into_iter().take(chan_first));
    shuffle_vec(&mut out, rng);
    out
}
