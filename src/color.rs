//! Lab colours, and how far apart two pictures are.

use image::GenericImageView;

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn lab_f(t: f32) -> f32 {
    const DELTA: f32 = 6.0 / 29.0;
    if t > DELTA * DELTA * DELTA { t.cbrt() } else { t / (3.0 * DELTA * DELTA) + 4.0 / 29.0 }
}

fn linear_to_srgb(c: f32) -> f32 {
    if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

fn lab_f_inv(t: f32) -> f32 {
    const DELTA: f32 = 6.0 / 29.0;
    if t > DELTA { t * t * t } else { 3.0 * DELTA * DELTA * (t - 4.0 / 29.0) }
}

/// CIELAB -> sRGB (0-1 per channel), gamut-clamped.
pub fn lab_to_rgb(lab: [f32; 3]) -> [f32; 3] {
    let fy = (lab[0] + 16.0) / 116.0;
    let fx = fy + lab[1] / 500.0;
    let fz = fy - lab[2] / 200.0;

    let x = 0.95047 * lab_f_inv(fx);
    let y = 1.00000 * lab_f_inv(fy);
    let z = 1.08883 * lab_f_inv(fz);

    let r = 3.2404542 * x - 1.5371385 * y - 0.4985314 * z;
    let g = -0.969266 * x + 1.8760108 * y + 0.0415560 * z;
    let b = 0.0556434 * x - 0.2040259 * y + 1.0572252 * z;

    [linear_to_srgb(r).clamp(0.0, 1.0), linear_to_srgb(g).clamp(0.0, 1.0), linear_to_srgb(b).clamp(0.0, 1.0)]
}

/// sRGB (0-1 per channel) -> CIELAB. L in [0,100], a*/b* roughly +-128.
pub fn rgb_to_lab(rgb: [f32; 3]) -> [f32; 3] {
    let r = srgb_to_linear(rgb[0]);
    let g = srgb_to_linear(rgb[1]);
    let b = srgb_to_linear(rgb[2]);

    let x = 0.4124564 * r + 0.3575761 * g + 0.1804375 * b;
    let y = 0.2126729 * r + 0.7151522 * g + 0.0721750 * b;
    let z = 0.0193339 * r + 0.119192 * g + 0.9503041 * b;

    let fx = lab_f(x / 0.95047);
    let fy = lab_f(y / 1.00000);
    let fz = lab_f(z / 1.08883);

    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

const HIST_L: usize = 4;
const HIST_A: usize = 6;
const HIST_B: usize = 6;
const HIST_N: usize = HIST_L * HIST_A * HIST_B;

#[derive(Clone, Debug)]
pub struct ColorProfile {
    pub hist: [f32; HIST_N],
    pub vibrancy: f32,
}

pub fn color_profile(img: &image::DynamicImage) -> ColorProfile {
    let small = img.resize_exact(64, 64, image::imageops::FilterType::Triangle);

    let mut hist = [0.0f32; HIST_N];
    let mut total_w = 0.0f32;
    let mut chroma_sum = 0.0f32;
    let mut vivid_count = 0u32;
    let mut pixel_count = 0u32;
    const VIVID_CHROMA: f32 = 25.0;
    for (_x, _y, px) in small.pixels() {
        let lab = rgb_to_lab([px[0] as f32 / 255.0, px[1] as f32 / 255.0, px[2] as f32 / 255.0]);
        let (l, a, b) = (lab[0], lab[1], lab[2]);
        let li = ((l / 100.0).clamp(0.0, 0.999) * HIST_L as f32) as usize;
        let ai = (((a + 90.0) / 188.0).clamp(0.0, 0.999) * HIST_A as f32) as usize;
        let bi = (((b + 110.0) / 205.0).clamp(0.0, 0.999) * HIST_B as f32) as usize;
        // +1 baseline so all-grey images don't collapse to a zero profile.
        let chroma = (a * a + b * b).sqrt();
        let w = chroma + 1.0;
        hist[li * HIST_A * HIST_B + ai * HIST_B + bi] += w;
        total_w += w;
        chroma_sum += chroma;
        if chroma >= VIVID_CHROMA {
            vivid_count += 1;
        }
        pixel_count += 1;
    }
    if total_w > 0.0 {
        for v in &mut hist {
            *v /= total_w;
        }
    }
    let mean_chroma = if pixel_count > 0 { chroma_sum / pixel_count as f32 } else { 0.0 };
    let vivid_frac = if pixel_count > 0 { vivid_count as f32 / pixel_count as f32 } else { 0.0 };
    let vibrancy = 0.5 * (mean_chroma / 60.0).clamp(0.0, 1.0) + 0.5 * vivid_frac;
    ColorProfile { hist, vibrancy }
}

/// 1 - histogram intersection. Range [0, 1]; 0 identical, 1 disjoint.
pub fn profile_distance(a: &ColorProfile, b: &ColorProfile) -> f64 {
    let mut inter = 0.0f64;
    for i in 0..HIST_N {
        inter += a.hist[i].min(b.hist[i]) as f64;
    }
    1.0 - inter
}
