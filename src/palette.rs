//! Accent and swatches taken from a picture.

use std::path::PathBuf;

use crate::color::{lab_to_rgb, rgb_to_lab};
use crate::dirs;
use crate::rng::{rng_f64, rng_index};

type Lab = [f32; 3];

/// The colours of a wallpaper, in Lab.
pub struct Palette {
    /// Readable on Gruvbox's dark background.
    accent: Lab,
    /// Each with its share of the picture, largest first.
    swatches: Vec<(Lab, f32)>,
}

const K: usize = 6;
const ITERS: usize = 14;

pub fn extract_palette(img: &image::DynamicImage) -> Palette {
    let small = img.resize_exact(96, 96, image::imageops::FilterType::Triangle);
    let rgb = small.to_rgb8();
    let px: Vec<Lab> = rgb
        .pixels()
        .map(|p| rgb_to_lab([p.0[0] as f32 / 255.0, p.0[1] as f32 / 255.0, p.0[2] as f32 / 255.0]))
        .collect();

    // Seeded by the picture, so it always gives the same palette.
    let mut seed: u64 = 0x9E37_79B9;
    for p in px.iter().step_by(97) {
        seed = seed.wrapping_mul(0x100000001B3).wrapping_add((p[0] * 7.0 + p[1] * 3.0 + p[2]) as i64 as u64);
    }

    let mut centers = seed_centers(&px, &mut seed);
    let assign = cluster(&px, &mut centers);

    let mut counts = [0usize; K];
    for &a in &assign {
        counts[a] += 1;
    }
    let n = px.len() as f32;
    let mut swatches: Vec<(Lab, f32)> =
        centers.iter().zip(counts.iter()).filter(|&(_, &c)| c > 0).map(|(&lab, &c)| (lab, c as f32 / n)).collect();
    swatches.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());

    // A small vivid area beats a large grey one, a few stray pixels do not.
    let accent_raw = swatches
        .iter()
        .map(|&(lab, w)| {
            let chroma = (lab[1] * lab[1] + lab[2] * lab[2]).sqrt();
            (chroma.powf(1.2) * w.sqrt(), lab)
        })
        .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap())
        .map(|(_, lab)| lab)
        .unwrap_or([60.0, 20.0, 30.0]);

    Palette { accent: normalise_accent(accent_raw), swatches }
}

/// k-means++: each next centre far from the ones before it.
fn seed_centers(px: &[Lab], seed: &mut u64) -> Vec<Lab> {
    let mut centers: Vec<Lab> = Vec::with_capacity(K);
    centers.push(px[rng_index(seed, px.len())]);
    while centers.len() < K {
        let d2: Vec<f64> =
            px.iter().map(|p| centers.iter().map(|c| dist2(p, c) as f64).fold(f64::MAX, f64::min)).collect();
        let total: f64 = d2.iter().sum();
        if total <= 0.0 {
            centers.push(px[rng_index(seed, px.len())]);
            continue;
        }
        let mut r = rng_f64(seed) * total;
        let mut chosen = px.len() - 1;
        for (i, d) in d2.iter().enumerate() {
            r -= d;
            if r <= 0.0 {
                chosen = i;
                break;
            }
        }
        centers.push(px[chosen]);
    }
    centers
}

/// Moves the centres to where the pixels are; which centre each pixel ended with.
fn cluster(px: &[Lab], centers: &mut [Lab]) -> Vec<usize> {
    let mut assign = vec![0usize; px.len()];
    for _ in 0..ITERS {
        let mut moved = false;
        for (i, p) in px.iter().enumerate() {
            let mut best = 0;
            let mut bd = f32::MAX;
            for (k, c) in centers.iter().enumerate() {
                let d = dist2(p, c);
                if d < bd {
                    bd = d;
                    best = k;
                }
            }
            if assign[i] != best {
                assign[i] = best;
                moved = true;
            }
        }
        let mut sums = [[0.0f64; 3]; K];
        let mut counts = [0usize; K];
        for (i, p) in px.iter().enumerate() {
            let k = assign[i];
            for c in 0..3 {
                sums[k][c] += p[c] as f64;
            }
            counts[k] += 1;
        }
        for k in 0..K {
            if counts[k] > 0 {
                for c in 0..3 {
                    centers[k][c] = (sums[k][c] / counts[k] as f64) as f32;
                }
            }
        }
        if !moved {
            break;
        }
    }
    assign
}

fn dist2(a: &Lab, b: &Lab) -> f32 {
    let dl = a[0] - b[0];
    let da = a[1] - b[1];
    let db = a[2] - b[2];
    dl * dl + da * da + db * db
}

/// Bring the accent into a range that reads on #1d2021. Grey becomes a warm grey.
fn normalise_accent(lab: Lab) -> Lab {
    let mut l = lab[0].clamp(48.0, 72.0);
    let (mut a, mut b) = (lab[1], lab[2]);
    let chroma = (a * a + b * b).sqrt();
    if chroma < 28.0 {
        let f = if chroma < 1.0 { 0.0 } else { (28.0 / chroma).min(2.5) };
        if f == 0.0 {
            a = 8.0;
            b = 18.0;
        } else {
            a *= f;
            b *= f;
        }
    }
    let bg_lum = luminance(lab_to_rgb([13.0, 1.0, 1.0])); // #1d2021
    for _ in 0..10 {
        let lum = luminance(lab_to_rgb([l, a, b]));
        let ratio = (lum.max(bg_lum) + 0.05) / (lum.min(bg_lum) + 0.05);
        if ratio >= 2.8 || l >= 88.0 {
            break;
        }
        l += 4.0;
    }
    [l, a, b]
}

fn luminance(rgb: Lab) -> f32 {
    fn lin(c: f32) -> f32 {
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    }
    0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2])
}

fn lab_hex(lab: Lab) -> String {
    let rgb = lab_to_rgb(lab);
    format!(
        "#{:02x}{:02x}{:02x}",
        (rgb[0] * 255.0).round() as u8,
        (rgb[1] * 255.0).round() as u8,
        (rgb[2] * 255.0).round() as u8,
    )
}

fn scale_chroma(lab: Lab, l: f32, cf: f32) -> Lab {
    [l, lab[1] * cf, lab[2] * cf]
}

fn mix(a: Lab, b: Lab, t: f32) -> Lab {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// Write `colors.lua` and `colors.json`, never leaving a half-written file to be read. `kind` is
/// `image` or `shader`.
pub fn write_colors(pal: &Palette, image: &str, output: &str, kind: &str) -> std::io::Result<PathBuf> {
    let dir = dirs::cache();
    std::fs::create_dir_all(&dir)?;

    let accent = lab_hex(pal.accent);
    let accent_bright = lab_hex(scale_chroma(pal.accent, (pal.accent[0] + 12.0).min(90.0), 1.05));
    let accent_dim = lab_hex(scale_chroma(pal.accent, pal.accent[0] * 0.62, 0.75));
    // Gruvbox, pulled a little towards the wallpaper.
    let bg_dark = pal
        .swatches
        .iter()
        .filter(|(lab, _)| lab[0] < 40.0)
        .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
        .map(|&(lab, _)| lab)
        .unwrap_or([13.0, 1.0, 1.0]);
    let bg_tint = lab_hex(mix([13.0, 1.0, 1.0], bg_dark, 0.18));
    let fg_tint = lab_hex(mix([78.0, 2.0, 18.0], pal.accent, 0.12));
    let swatches: Vec<String> = pal.swatches.iter().map(|&(lab, _)| lab_hex(lab)).collect();

    let lua = {
        let sw = swatches.iter().map(|s| format!("\"{s}\"")).collect::<Vec<_>>().join(", ");
        format!(
            "-- Written by muralis; do not edit.\n\
             return {{\n\
             \x20 accent        = \"{accent}\",\n\
             \x20 accent_bright = \"{accent_bright}\",\n\
             \x20 accent_dim    = \"{accent_dim}\",\n\
             \x20 bg_tint       = \"{bg_tint}\",\n\
             \x20 fg_tint       = \"{fg_tint}\",\n\
             \x20 swatches      = {{ {sw} }},\n\
             \x20 image         = \"{}\",\n\
             \x20 output        = \"{}\",\n\
             \x20 kind          = \"{kind}\",\n\
             }}\n",
            image.replace('\\', "\\\\").replace('"', "\\\""),
            output.replace('\\', "\\\\").replace('"', "\\\""),
        )
    };
    let lua_path = dir.join("colors.lua");
    let tmp = dir.join("colors.lua.tmp");
    std::fs::write(&tmp, lua)?;
    std::fs::rename(&tmp, &lua_path)?;

    let json = serde_json::json!({
        "accent": accent,
        "accent_bright": accent_bright,
        "accent_dim": accent_dim,
        "bg_tint": bg_tint,
        "fg_tint": fg_tint,
        "swatches": swatches,
        "image": image,
        "output": output,
        "kind": kind,
    });
    let jtmp = dir.join("colors.json.tmp");
    std::fs::write(&jtmp, serde_json::to_vec_pretty(&json)?)?;
    std::fs::rename(&jtmp, dir.join("colors.json"))?;

    Ok(lua_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(f: impl Fn(u32) -> [u8; 3]) -> Palette {
        extract_palette(&image::RgbImage::from_fn(64, 64, |x, _| image::Rgb(f(x))).into())
    }

    #[test]
    fn small_vivid_area_wins() {
        let p = picture(|x| if x < 8 { [220, 40, 30] } else { [90, 90, 90] });
        let red = lab_to_rgb(p.accent);
        assert!(red[0] > red[1] * 1.5 && red[0] > red[2] * 1.5, "{red:?}");
        assert!(p.swatches.is_sorted_by(|a, b| a.1 >= b.1));
    }

    #[test]
    fn same_picture_same_palette() {
        let f = |x: u32| [(x * 4) as u8, 80, (255 - x * 3) as u8];
        assert_eq!(picture(f).accent, picture(f).accent);
    }
}
