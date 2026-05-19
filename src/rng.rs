//! A small random number generator.

use std::io::Read;

/// Seed from /dev/urandom; time+pid fallback if kernel RNG unavailable.
pub fn make_seed() -> u64 {
    let mut buf = [0u8; 8];
    if let Ok(mut f) = std::fs::File::open("/dev/urandom")
        && f.read_exact(&mut buf).is_ok()
    {
        return u64::from_le_bytes(buf);
    }
    eprintln!("warning: /dev/urandom unavailable; falling back to time+pid seed");
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
    t.as_secs().wrapping_mul(6364136223846793005).wrapping_add(t.subsec_nanos() as u64)
        ^ (std::process::id() as u64).wrapping_mul(1442695040888963407)
}

/// splitmix64
pub fn rng_next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E3779B97F4A7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
    z ^ (z >> 31)
}

/// Unbiased index in [0, n) via rejection.
pub fn rng_index(state: &mut u64, n: usize) -> usize {
    debug_assert!(n > 0);
    let n64 = n as u64;
    let bound = u64::MAX - (u64::MAX % n64);
    loop {
        let r = rng_next(state);
        if r < bound {
            return (r % n64) as usize;
        }
    }
}

/// Uniform f64 in [0, 1).
pub fn rng_f64(state: &mut u64) -> f64 {
    (rng_next(state) >> 11) as f64 * (1.0 / ((1u64 << 53) as f64))
}

/// Weighted index in [0, weights.len()). Returns None if total <= 0.
/// Non-finite or negative weights are clamped to 0.
pub fn weighted_pick(weights: &[f64], state: &mut u64) -> Option<usize> {
    let total: f64 = weights.iter().map(|w| if w.is_finite() && *w > 0.0 { *w } else { 0.0 }).sum();
    if total <= 0.0 {
        return None;
    }
    let mut r = rng_f64(state) * total;
    for (i, w) in weights.iter().enumerate() {
        let w = if w.is_finite() && *w > 0.0 { *w } else { 0.0 };
        r -= w;
        if r <= 0.0 {
            return Some(i);
        }
    }
    Some(weights.len() - 1)
}

pub fn shuffle_vec<T>(v: &mut [T], state: &mut u64) {
    for i in (1..v.len()).rev() {
        let j = rng_index(state, i + 1);
        v.swap(i, j);
    }
}
