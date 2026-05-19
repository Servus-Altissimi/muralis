//! The commands that set a wallpaper and run hooks.

use std::path::PathBuf;
use std::process::Command;

use crate::config::SetterCfg;

fn substitute(arg: &str, output: &str, path: &str) -> String {
    arg.replace("{output}", output).replace("{path}", path)
}

pub fn build_setter_argv(setter: &SetterCfg, assignments: &[(String, PathBuf)]) -> Vec<String> {
    let mut argv = Vec::new();
    argv.extend(setter.prefix.iter().cloned());
    for (output, path) in assignments {
        let p = path.to_str().unwrap_or("");
        for tmpl in &setter.repeat {
            argv.push(substitute(tmpl, output, p));
        }
    }
    argv.extend(setter.suffix.iter().cloned());
    argv
}

pub fn substitute_hook(arg: &str, first_output: &str, first_image: &str) -> String {
    arg.replace("{first_image}", first_image).replace("{first_output}", first_output)
}

/// Closed stdio prevents children hanging on tty detection or inherited pipes.
pub fn run_silent(cmd: &mut Command) -> std::io::Result<std::process::ExitStatus> {
    cmd.stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
}
