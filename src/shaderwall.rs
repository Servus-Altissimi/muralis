//! The live wallpaper: one wgsl-saver, stopped before any image goes up.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::apply::{Applied, run_hooks};
use crate::config::{ShaderCfg, load_config, pick_device};
use crate::palette::{extract_palette, write_colors};
use crate::rng::{make_seed, rng_index};
use crate::setter::run_silent;
use crate::{Result, dirs, history};

/// `arg` is a shader by name or path, `off`, or nothing for a random one.
pub fn run(arg: Option<&str>) -> Result<()> {
    let config = load_config();
    if arg == Some("off") {
        stop();
        println!("Shader wallpaper stopped.");
        return Ok(());
    }
    let path = start(&config.shader, arg).map_err(|e| format!("shader: {e}"))?;
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("?");
    let shown =
        Applied { output: "-".into(), url: format!("shader://{name}"), stored: path.to_string_lossy().into_owned() };
    history::append("shader", &[shown]);
    if config.shader.capture_palette && capture_palette(&path).is_some() {
        let (_, device) = pick_device(&config);
        run_hooks(&device, "-", "");
    }
    Ok(())
}

fn shader_dir(cfg: &ShaderCfg) -> PathBuf {
    match cfg.dir.trim() {
        "" => dirs::home().join(".local/share/wgsl-saver/shaders"),
        dir => dirs::expand(dir),
    }
}

fn list_shaders(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut v: Vec<PathBuf> =
        rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "wgsl")).collect();
    v.sort();
    v
}

/// Matches how [start] runs it, so a wgsl-saver running as screensaver stays.
pub fn stop() {
    let _ = run_silent(Command::new("pkill").args(["-f", "wgsl-saver --wallpaper"]));
}

/// The shader file for `name`: a path, or a name in `dir` with or without `.wgsl`.
fn find(dir: &Path, name: &str) -> std::result::Result<PathBuf, String> {
    let direct = dirs::expand(name);
    if direct.is_file() {
        return Ok(direct);
    }
    let named = dir.join(format!("{}.wgsl", name.trim_end_matches(".wgsl")));
    if named.is_file() {
        return Ok(named);
    }
    Err(format!("shader '{name}' not found (tried {} and {})", direct.display(), named.display()))
}

fn start(cfg: &ShaderCfg, arg: Option<&str>) -> std::result::Result<PathBuf, String> {
    let dir = shader_dir(cfg);
    let path = match arg {
        Some(name) => find(&dir, name)?,
        None => {
            let mut all = list_shaders(&dir);
            if all.is_empty() {
                return Err(format!("no .wgsl files in {}", dir.display()));
            }
            all.swap_remove(rng_index(&mut make_seed(), all.len()))
        }
    };

    stop();
    let child = Command::new("wgsl-saver")
        .arg("--wallpaper")
        .arg("--fps")
        .arg(cfg.fps.to_string())
        .arg(&path)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("spawn wgsl-saver: {e}"))?;
    println!("Shader wallpaper: {} (pid {})", path.display(), child.id());
    Ok(path)
}

/// Take the palette from a picture of the primary output, once the shader has settled. None when
/// that did not work.
fn capture_palette(shader_path: &Path) -> Option<()> {
    std::thread::sleep(std::time::Duration::from_millis(2500));

    let (name, w, h, x, y) = primary_output_geometry()?;
    let display = std::env::var("DISPLAY").unwrap_or_else(|_| ":0".into());
    let cap = std::env::temp_dir().join(format!("muralis-shader-cap-{}.png", std::process::id()));
    let status = run_silent(Command::new("ffmpeg").args([
        "-loglevel",
        "error",
        "-y",
        "-f",
        "x11grab",
        "-video_size",
        &format!("{w}x{h}"),
        "-i",
        &format!("{display}+{x},{y}"),
        "-frames:v",
        "1",
        cap.to_str()?,
    ]))
    .ok()?;
    if !status.success() {
        eprintln!("shader palette: ffmpeg capture failed");
        return None;
    }
    let img = image::open(&cap).ok()?;
    let pal = extract_palette(&img);
    let label = format!("shader://{}", shader_path.file_name()?.to_str()?);
    if let Err(e) = write_colors(&pal, &label, &name, "shader") {
        eprintln!("shader palette: write colors failed: {e}");
    } else {
        println!("Shader palette extracted from {name} capture");
    }
    // The gallery of tessera shows this one for the shader.
    let stem = shader_path.file_stem().and_then(|s| s.to_str()).unwrap_or("shader");
    let thumb_dir = dirs::cache().join("thumbs");
    if std::fs::create_dir_all(&thumb_dir).is_ok() {
        let thumb = img.resize(4096, 560, image::imageops::FilterType::Triangle);
        let path = thumb_dir.join(format!("shader-{stem}.png"));
        if let Err(e) = thumb.save(&path) {
            eprintln!("shader thumb: save {} failed: {e}", path.display());
        }
    }
    let _ = std::fs::remove_file(&cap);
    Some(())
}

/// Name, width, height, x and y of the primary output, or of the first one in use.
fn primary_output_geometry() -> Option<(String, u32, u32, u32, u32)> {
    let out = Command::new("xrandr").output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut fallback = None;
    for line in text.lines() {
        if !line.contains(" connected") {
            continue;
        }
        let name = line.split_whitespace().next()?.to_string();
        let geo = line.split_whitespace().find_map(|tok| {
            let (res, rest) = tok.split_once('+')?;
            let (ws, hs) = res.split_once('x')?;
            let (xs, ys) = rest.split_once('+')?;
            Some((ws.parse::<u32>().ok()?, hs.parse::<u32>().ok()?, xs.parse::<u32>().ok()?, ys.parse::<u32>().ok()?))
        });
        if let Some((w, h, x, y)) = geo {
            if line.contains(" primary ") {
                return Some((name, w, h, x, y));
            }
            if fallback.is_none() {
                fallback = Some((name, w, h, x, y));
            }
        }
    }
    fallback
}
