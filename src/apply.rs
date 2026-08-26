//! Putting chosen images on the screens, and what follows from that.

use std::collections::HashSet;
use std::path::PathBuf;
use std::process::Command;

use crate::aspect::connected_outputs;
use crate::config::{Config, DeviceCfg};
use crate::palette::{extract_palette, write_colors};
use crate::setter::{build_setter_argv, run_silent, substitute_hook};
use crate::{Result, history, shaderwall, store};

/// An image on an output, and where it came from.
pub struct Applied {
    pub output: String,
    pub url: String,
    pub stored: String,
}

/// The connected outputs, each with whether it is landscape. `only` keeps the named ones; None
/// when one of those is not connected.
pub fn targets(device: &DeviceCfg, only: &[String]) -> Option<Vec<(String, bool)>> {
    let mut outputs = connected_outputs(device);
    println!("Detected outputs: {outputs:?}");
    if let Some(name) = only.iter().find(|name| !outputs.iter().any(|(o, _)| o == *name)) {
        let available: Vec<&str> = outputs.iter().map(|(o, _)| o.as_str()).collect();
        eprintln!("--output '{name}' not connected; have: {}", available.join(", "));
        return None;
    }
    if !only.is_empty() {
        outputs.retain(|(o, _)| only.contains(o));
        println!("Restricted to outputs: {outputs:?}");
    }
    Some(outputs)
}

/// Set the images, log them, take the palette from the first and prune the store. Outputs left
/// out keep what they show.
pub fn set_wallpapers(config: &Config, device: &DeviceCfg, category: &str, applied: &[Applied]) -> Result<()> {
    if config.shader.kill_on_apply {
        shaderwall::stop();
    }
    let images: Vec<(String, PathBuf)> = applied.iter().map(|a| (a.output.clone(), a.stored.clone().into())).collect();
    eprintln!("Running {} ...", device.setter.command);
    run_silent(Command::new(&device.setter.command).args(build_setter_argv(&device.setter, &images)))?;
    history::append(category, applied);

    let Some(first) = applied.first() else { return Ok(()) };
    match image::open(&first.stored) {
        Ok(img) => match write_colors(&extract_palette(&img), &first.stored, &first.output, "image") {
            Ok(p) => println!("Palette written to {}", p.display()),
            Err(e) => eprintln!("palette: write failed: {e}"),
        },
        Err(e) => eprintln!("palette: open {} failed: {e}", first.stored),
    }
    run_hooks(device, &first.output, &first.stored);

    if config.store.enabled {
        store::prune(config.store.keep);
    }
    Ok(())
}

/// `$MURALIS_SKIP_HOOK` holds the commands to leave out, separated by commas.
pub fn run_hooks(device: &DeviceCfg, first_output: &str, first_image: &str) {
    let skip = std::env::var("MURALIS_SKIP_HOOK").unwrap_or_default();
    let skip: HashSet<&str> = skip.split(',').map(str::trim).collect();
    for hook in &device.hooks {
        if skip.contains(hook.command.as_str()) {
            eprintln!("Skipping hook (MURALIS_SKIP_HOOK): {}", hook.command);
            continue;
        }
        eprintln!("Running hook: {} ...", hook.command);
        let args = hook.args.iter().map(|a| substitute_hook(a, first_output, first_image));
        let _ = run_silent(Command::new(&hook.command).args(args));
    }
}
