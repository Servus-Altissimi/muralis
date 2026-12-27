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

/// `n` random images from the better half of those within `reject_threshold`, or of all when too
/// few are. Random, so that runs do not keep landing on the same best one.
fn pick_by_profile<'a>(
    ref_profile: &ColorProfile,
    pool: &'a [ImgInfo],
    n: usize,
    state: &mut u64,
    reject_threshold: f64,
    vibrancy_bonus_max: f64,
) -> Vec<&'a ImgInfo> {
    let mut scored: Vec<(f64, f64, &ImgInfo)> = pool
        .iter()
        .map(|info| {
            let dist = profile_distance(ref_profile, &info.profile);
            (dist - f64::from(info.profile.vibrancy) * vibrancy_bonus_max, dist, info)
        })
        .collect();
    scored.sort_by(|a, b| a.0.total_cmp(&b.0));

    // By distance alone: a vivid image in the wrong colours stays out.
    let close = scored.iter().filter(|(_, dist, _)| *dist <= reject_threshold).count();
    if close >= n {
        scored.retain(|(_, dist, _)| *dist <= reject_threshold);
    } else {
        println!("Only {close} of {} candidates match in colour; using all of them.", scored.len());
    }
    scored.truncate((scored.len() / 2).max(12));
    let mut picks: Vec<&ImgInfo> = scored.into_iter().map(|(_, _, info)| info).collect();
    shuffle_vec(&mut picks, state);
    picks.truncate(n);
    picks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(url: &str, rgb: [u8; 3], vibrancy: f32) -> ImgInfo {
        let img = image::RgbImage::from_pixel(8, 8, image::Rgb(rgb)).into();
        let mut profile = crate::color::color_profile(&img);
        profile.vibrancy = vibrancy;
        ImgInfo { url: url.into(), profile, landscape: false }
    }

    #[test]
    fn vivid_never_beats_the_wrong_colour() {
        let reference = image("ref", [200, 30, 30], 0.0);
        let mut pool = vec![image("vivid blue", [20, 30, 220], 1.0)];
        pool.extend((0..20).map(|_| image("red", [200, 30, 30], 0.0)));
        // A bonus this large sorts the blue one first.
        for seed in 0..50 {
            let picks = pick_by_profile(&reference.profile, &pool, 3, &mut seed.clone(), 0.6, 5.0);
            assert_eq!(picks.len(), 3);
            assert!(picks.iter().all(|p| p.url == "red"), "seed {seed}");
        }
    }

    #[test]
    fn too_few_matches_take_any() {
        let reference = image("ref", [200, 30, 30], 0.0);
        let pool = [image("blue", [20, 30, 220], 0.0), image("red", [200, 30, 30], 0.0)];
        assert_eq!(pick_by_profile(&reference.profile, &pool, 2, &mut 1, 0.6, 0.05).len(), 2);
        assert!(pick_by_profile(&reference.profile, &[], 2, &mut 1, 0.6, 0.05).is_empty());
    }
}
