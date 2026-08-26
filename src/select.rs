//! Portrait picks that match the landscape ones.

use crate::color::{ColorProfile, profile_distance};
use crate::config::SelectionCfg;
use crate::image_info::ImgInfo;
use crate::rng::shuffle_vec;

/// Portrait picks colour-matched to the first landscape pick, or to the first
/// portrait when there is none.
pub fn match_portraits<'a>(
    land_picks: &[&ImgInfo],
    port_imgs: &'a [ImgInfo],
    n: usize,
    state: &mut u64,
    cfg: &SelectionCfg,
) -> Vec<&'a ImgInfo> {
    let Some(reference) = land_picks.first().copied().or(port_imgs.first()) else { return vec![] };
    pick_by_profile(&reference.profile, port_imgs, n, state, cfg.match_reject_threshold, cfg.vibrancy_bonus_max)
}

/// Hard-rejects candidates above reject_threshold, then draws uniformly from the
/// top window of survivors so successive runs don't keep landing on the same near-best.
fn pick_by_profile<'a>(
    ref_profile: &ColorProfile,
    pool: &'a [ImgInfo],
    n: usize,
    state: &mut u64,
    reject_threshold: f64,
    vibrancy_bonus_max: f64,
) -> Vec<&'a ImgInfo> {
    if pool.is_empty() || n == 0 {
        return vec![];
    }

    // Distance primary; vibrancy a small tie-breaker. Threshold check uses raw
    // distance so bonus can't smuggle a bad-palette image past the cutoff.
    let mut scored: Vec<(f64, f64, usize)> = pool
        .iter()
        .enumerate()
        .map(|(i, info)| {
            let dist = profile_distance(ref_profile, &info.profile);
            let bonus = info.profile.vibrancy as f64 * vibrancy_bonus_max;
            (dist - bonus, dist, i)
        })
        .collect();
    scored.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());

    let eligible_end = scored.partition_point(|(_, d, _)| *d <= reject_threshold);
    let effective_pool = if eligible_end >= n {
        eligible_end
    } else {
        eprintln!(
            "pick_by_profile: only {eligible_end}/{} candidates passed colour \
             threshold (needed {n}); relaxing to full pool",
            scored.len()
        );
        scored.len()
    };

    let window = (effective_pool / 2).max(12).min(effective_pool);
    let mut window_idx: Vec<usize> = scored[..window].iter().map(|(_, _, i)| *i).collect();
    shuffle_vec(&mut window_idx, state);

    window_idx.into_iter().take(n).map(|i| &pool[i]).collect()
}
