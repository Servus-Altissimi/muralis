//! The config file and its defaults.

use std::cmp::Ordering;
use std::path::PathBuf;
use std::process::Command;

use serde::Deserialize;

use crate::dirs;

const DEFAULT_CONFIG: &str = include_str!("../config.default.toml");

#[derive(Deserialize, Default)]
pub struct Config {
    #[serde(default)]
    pub chan: ChanCfg,
    #[serde(default)]
    pub reddit: RedditCfg,
    #[serde(default)]
    pub selection: SelectionCfg,
    #[serde(default)]
    pub store: StoreCfg,
    #[serde(default)]
    pub shader: ShaderCfg,
    #[serde(default)]
    pub device: std::collections::BTreeMap<String, DeviceCfg>,
    #[serde(default, rename = "category")]
    pub categories: Vec<CategoryCfg>,
}

/// The wallpapers kept on disk.
#[derive(Clone, Deserialize)]
pub struct StoreCfg {
    #[serde(default = "default_store_enabled")]
    pub enabled: bool,
    #[serde(default = "default_store_keep")]
    pub keep: usize,
}
impl Default for StoreCfg {
    fn default() -> Self {
        Self { enabled: default_store_enabled(), keep: default_store_keep() }
    }
}
fn default_store_enabled() -> bool {
    true
}
fn default_store_keep() -> usize {
    80
}

/// The live wallpaper, by wgsl-saver.
#[derive(Clone, Deserialize)]
pub struct ShaderCfg {
    #[serde(default)]
    pub dir: String,
    #[serde(default = "default_shader_fps")]
    pub fps: u32,
    #[serde(default = "default_true")]
    pub kill_on_apply: bool,
    #[serde(default = "default_true")]
    pub capture_palette: bool,
}
impl Default for ShaderCfg {
    fn default() -> Self {
        Self {
            dir: String::new(),
            fps: default_shader_fps(),
            kill_on_apply: default_true(),
            capture_palette: default_true(),
        }
    }
}
fn default_shader_fps() -> u32 {
    30
}
fn default_true() -> bool {
    true
}

/// A named pool. Each run picks one, weighted, and adds its boards and subs to the base ones, so
/// a roll never mixes the colours of two pools.
#[derive(Clone, Deserialize, Default)]
pub struct CategoryCfg {
    pub name: String,
    #[serde(default = "default_category_weight")]
    pub weight: f64,
    /// From one hour until another, over midnight when the first is later.
    #[serde(default)]
    pub hours: Option<[u8; 2]>,
    #[serde(default)]
    pub chan_boards: Vec<String>,
    #[serde(default)]
    pub reddit_subs: Vec<String>,
    #[serde(default)]
    pub allow_nsfw: Option<bool>,
}
fn default_category_weight() -> f64 {
    1.0
}

impl CategoryCfg {
    pub fn active_at_hour(&self, hour: u8) -> bool {
        match self.hours {
            None => true,
            Some([s, e]) => {
                let (s, e) = (s.min(24), e.min(24));
                match s.cmp(&e) {
                    Ordering::Equal => true,
                    Ordering::Less => (s..e).contains(&hour),
                    Ordering::Greater => hour >= s || hour < e,
                }
            }
        }
    }
}

#[derive(Clone, Deserialize, Default)]
pub struct ChanCfg {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub boards: Vec<String>,
    #[serde(default = "default_per_board_cap")]
    pub per_board_cap: usize,
}
fn default_per_board_cap() -> usize {
    1000
}

#[derive(Clone, Deserialize, Default)]
pub struct RedditCfg {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub user_agent: String,
    #[serde(default)]
    pub listing: String,
    #[serde(default)]
    pub time: String,
    #[serde(default)]
    pub limit: u32,
    #[serde(default)]
    pub allow_nsfw: bool,
    #[serde(default = "default_per_sub_cap")]
    pub per_sub_cap: usize,
    #[serde(default)]
    pub subs: Vec<String>,
    /// Smallest source image, on top of what the device asks.
    #[serde(default)]
    pub min_resolution: [u32; 2],
}
fn default_per_sub_cap() -> usize {
    25
}

#[derive(Clone, Deserialize)]
pub struct SelectionCfg {
    #[serde(default = "default_pool_size")]
    pub pool_size: usize,
    #[serde(default = "default_thumb_concurrency")]
    pub thumbnail_concurrency: usize,
    #[serde(default = "default_match_threshold")]
    pub match_reject_threshold: f64,
    #[serde(default = "default_vibrancy_bonus")]
    pub vibrancy_bonus_max: f64,
}
impl Default for SelectionCfg {
    fn default() -> Self {
        Self {
            pool_size: default_pool_size(),
            thumbnail_concurrency: default_thumb_concurrency(),
            match_reject_threshold: default_match_threshold(),
            vibrancy_bonus_max: default_vibrancy_bonus(),
        }
    }
}
fn default_pool_size() -> usize {
    1500
}
fn default_thumb_concurrency() -> usize {
    80
}
fn default_match_threshold() -> f64 {
    0.60
}
fn default_vibrancy_bonus() -> f64 {
    0.05
}

#[derive(Clone, Deserialize, Default)]
pub struct DeviceCfg {
    #[serde(default)]
    pub default: bool,
    #[serde(default)]
    pub hostnames: Vec<String>,
    #[serde(default = "default_output_source")]
    pub output_source: String,
    #[serde(default)]
    pub outputs: Vec<OutputCfg>,
    #[serde(default = "default_min_land")]
    pub min_landscape: [u32; 2],
    #[serde(default = "default_min_port")]
    pub min_portrait: [u32; 2],
    #[serde(default = "default_ratio_min")]
    pub ratio_min: f32,
    #[serde(default = "default_ratio_max")]
    pub ratio_max: f32,
    #[serde(default = "default_temp_dir")]
    pub temp_dir: String,
    #[serde(default = "default_temp_prefix")]
    pub temp_prefix: String,
    #[serde(default)]
    pub setter: SetterCfg,
    #[serde(default)]
    pub hooks: Vec<HookCfg>,
}
pub fn default_output_source() -> String {
    "xrandr".into()
}
pub fn default_min_land() -> [u32; 2] {
    [1920, 1080]
}
pub fn default_min_port() -> [u32; 2] {
    [1080, 1920]
}
pub fn default_ratio_min() -> f32 {
    1.51
}
pub fn default_ratio_max() -> f32 {
    2.04
}
pub fn default_temp_dir() -> String {
    "/tmp".into()
}
pub fn default_temp_prefix() -> String {
    "muralis".into()
}

#[derive(Clone, Deserialize)]
pub struct OutputCfg {
    pub name: String,
    pub landscape: bool,
}

#[derive(Clone, Deserialize)]
pub struct SetterCfg {
    #[serde(default = "default_setter_cmd")]
    pub command: String,
    #[serde(default)]
    pub prefix: Vec<String>,
    #[serde(default = "default_setter_repeat")]
    pub repeat: Vec<String>,
    #[serde(default)]
    pub suffix: Vec<String>,
}
impl Default for SetterCfg {
    fn default() -> Self {
        Self { command: default_setter_cmd(), prefix: vec![], repeat: default_setter_repeat(), suffix: vec![] }
    }
}
fn default_setter_cmd() -> String {
    "xwallpaper".into()
}
fn default_setter_repeat() -> Vec<String> {
    vec!["--output".into(), "{output}".into(), "--zoom".into(), "{path}".into()]
}

#[derive(Clone, Deserialize)]
pub struct HookCfg {
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
}

pub fn config_path() -> PathBuf {
    std::env::var_os("MURALIS_CONFIG")
        .filter(|p| !p.is_empty())
        .map_or_else(|| dirs::config().join("config.toml"), PathBuf::from)
}

pub fn load_config() -> Config {
    let path = config_path();
    if !path.exists() {
        if let Some(parent) = path.parent()
            && let Err(e) = std::fs::create_dir_all(parent)
        {
            eprintln!("could not create {}: {e}", parent.display());
        }
        if let Err(e) = std::fs::write(&path, DEFAULT_CONFIG) {
            eprintln!("could not write default {}: {e}", path.display());
        } else {
            eprintln!("Wrote default config to {}. Edit and re-run.", path.display());
        }
    }
    match std::fs::read_to_string(&path) {
        Ok(s) => match toml::from_str::<Config>(&s) {
            Ok(c) => {
                eprintln!("Loaded config from {}", path.display());
                c
            }
            Err(e) => {
                eprintln!("{} parse error: {e}\nUsing defaults.", path.display());
                toml::from_str(DEFAULT_CONFIG).unwrap()
            }
        },
        Err(_) => toml::from_str(DEFAULT_CONFIG).unwrap(),
    }
}

pub fn pick_device(cfg: &Config) -> (String, DeviceCfg) {
    if let Ok(name) = std::env::var("MURALIS_DEVICE") {
        if let Some(d) = cfg.device.get(&name) {
            return (name, d.clone());
        }
        eprintln!("MURALIS_DEVICE={name} not in config; falling through");
    }
    let host = current_hostname().to_lowercase();
    if !host.is_empty() {
        for (k, d) in &cfg.device {
            if d.hostnames.iter().any(|h| h.to_lowercase() == host) {
                return (k.clone(), d.clone());
            }
        }
    }
    for (k, d) in &cfg.device {
        if d.default {
            return (k.clone(), d.clone());
        }
    }
    if let Some((k, d)) = cfg.device.iter().next() {
        return (k.clone(), d.clone());
    }
    eprintln!("no [device.*] entries; using built-in fallback profile");
    (
        "fallback".into(),
        DeviceCfg {
            default: true,
            output_source: default_output_source(),
            min_landscape: default_min_land(),
            min_portrait: default_min_port(),
            ratio_min: default_ratio_min(),
            ratio_max: default_ratio_max(),
            temp_dir: default_temp_dir(),
            temp_prefix: default_temp_prefix(),
            setter: SetterCfg::default(),
            ..Default::default()
        },
    )
}

fn current_hostname() -> String {
    if let Ok(h) = std::env::var("HOSTNAME")
        && !h.is_empty()
    {
        return h.trim().to_string();
    }
    if let Ok(out) = Command::new("hostname").output() {
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !s.is_empty() {
            return s;
        }
    }
    std::fs::read_to_string("/etc/hostname").map(|s| s.trim().to_string()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_parses() {
        let c: Config = toml::from_str(DEFAULT_CONFIG).unwrap();
        assert!(c.chan.enabled && c.reddit.enabled && !c.reddit.allow_nsfw);
        assert_eq!(c.device["desktop"].setter.command, "xwallpaper");
    }

    #[test]
    fn hours_wrap_midnight() {
        let active = |hours, hour| CategoryCfg { hours: Some(hours), ..Default::default() }.active_at_hour(hour);
        assert!(active([22, 6], 23) && active([22, 6], 5) && !active([22, 6], 6));
        assert!(active([8, 12], 8) && !active([8, 12], 12));
        assert!(active([5, 5], 17));
    }
}
