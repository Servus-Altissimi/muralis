//! Which outputs there are, and which images fit them.

use std::process::Command;

use crate::config::DeviceCfg;

#[derive(Clone, Copy)]
pub struct Aspect {
    pub min_land: (u32, u32),
    pub min_port: (u32, u32),
    pub rmin: f32,
    pub rmax: f32,
}

impl Aspect {
    pub fn from_device(d: &DeviceCfg) -> Self {
        Self {
            min_land: (d.min_landscape[0], d.min_landscape[1]),
            min_port: (d.min_portrait[0], d.min_portrait[1]),
            rmin: d.ratio_min,
            rmax: d.ratio_max,
        }
    }
    pub fn is_landscape(&self, w: u32, h: u32) -> bool {
        if w < self.min_land.0 || h < self.min_land.1 {
            return false;
        }
        let r = w as f32 / h as f32;
        r >= self.rmin && r <= self.rmax
    }
    pub fn is_portrait(&self, w: u32, h: u32) -> bool {
        if w < self.min_port.0 || h < self.min_port.1 {
            return false;
        }
        let r = h as f32 / w as f32;
        r >= self.rmin && r <= self.rmax
    }
}

pub fn connected_outputs(device: &DeviceCfg) -> Vec<(String, bool)> {
    if device.output_source == "manual" {
        if device.outputs.is_empty() {
            eprintln!("device output_source=manual but `outputs` is empty; nothing to render to");
        }
        return device.outputs.iter().map(|o| (o.name.clone(), o.landscape)).collect();
    }

    let Ok(out) = Command::new("xrandr").output() else {
        eprintln!("xrandr unavailable; using device.outputs override if any, else nothing");
        return device.outputs.iter().map(|o| (o.name.clone(), o.landscape)).collect();
    };

    let text = String::from_utf8_lossy(&out.stdout);
    let mut outputs = Vec::new();
    for line in text.lines() {
        if !line.contains(" connected ") {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(name) = parts.next() else { continue };
        for token in parts {
            let res = token.split('+').next().unwrap_or("");
            if let Some((ws, hs)) = res.split_once('x')
                && let (Ok(w), Ok(h)) = (ws.parse::<u32>(), hs.parse::<u32>())
            {
                outputs.push((name.to_string(), w >= h));
                break;
            }
        }
    }

    if outputs.is_empty() {
        eprintln!("xrandr returned no connected outputs; using device.outputs override if any");
        outputs = device.outputs.iter().map(|o| (o.name.clone(), o.landscape)).collect();
    }
    outputs
}
