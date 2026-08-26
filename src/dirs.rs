//! Where muralis keeps its files.

use std::env;
use std::path::PathBuf;

fn xdg(var: &str, fallback: &str) -> PathBuf {
    env::var_os(var).filter(|v| !v.is_empty()).map_or_else(|| home().join(fallback), PathBuf::from)
}

pub fn home() -> PathBuf {
    env::var_os("HOME").map_or_else(|| ".".into(), PathBuf::from)
}

pub fn config() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join("muralis")
}

pub fn data() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join("muralis")
}

pub fn state() -> PathBuf {
    xdg("XDG_STATE_HOME", ".local/state").join("muralis")
}

pub fn cache() -> PathBuf {
    xdg("XDG_CACHE_HOME", ".cache").join("muralis")
}

/// `p` with a leading `~/` written out.
pub fn expand(p: &str) -> PathBuf {
    p.strip_prefix("~/").map_or_else(|| PathBuf::from(p), |rest| home().join(rest))
}
