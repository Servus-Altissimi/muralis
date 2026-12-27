//! The command line.

pub enum Cmd {
    Reroll { outputs: Vec<String>, profile: Option<String> },
    Apply { path: String, outputs: Vec<String> },
    Local { outputs: Vec<String> },
    Fav { path: String },
    Unfav { path: String },
    Profiles,
    Shader { arg: Option<String> },
    Block { what: BlockWhat },
    Blocked,
}

pub enum BlockWhat {
    Image { path_or_url: String },
    Thread { thread: String },
    Keyword { keyword: String },
}

pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Cmd, String> {
    let mut outputs: Vec<String> = Vec::new();
    let mut profile: Option<String> = None;
    let mut positional: Vec<String> = Vec::new();

    while let Some(arg) = args.next() {
        if arg == "--output" || arg == "-o" {
            let v = args.next().ok_or("--output needs a value")?;
            push_split(&mut outputs, &v);
        } else if let Some(v) = arg.strip_prefix("--output=") {
            push_split(&mut outputs, v);
        } else if arg == "--profile" || arg == "-p" {
            profile = Some(args.next().ok_or("--profile needs a value")?);
        } else if let Some(v) = arg.strip_prefix("--profile=") {
            profile = Some(v.to_string());
        } else if arg == "--help" || arg == "-h" {
            return Err(USAGE.trim_start().to_string());
        } else if arg.starts_with('-') {
            return Err(format!("unknown flag '{arg}'\n{USAGE}"));
        } else {
            positional.push(arg);
        }
    }

    let path = |command: &str| positional.get(1).cloned().ok_or_else(|| format!("{command} needs an image path"));
    match positional.first().map(String::as_str) {
        None => Ok(Cmd::Reroll { outputs, profile }),
        Some("apply") => Ok(Cmd::Apply { path: path("apply")?, outputs }),
        Some("local") => Ok(Cmd::Local { outputs }),
        Some("fav") => Ok(Cmd::Fav { path: path("fav")? }),
        Some("unfav") => Ok(Cmd::Unfav { path: path("unfav")? }),
        Some("profiles") => Ok(Cmd::Profiles),
        Some("shader") => Ok(Cmd::Shader { arg: positional.get(1).cloned() }),
        Some("block") => Ok(Cmd::Block { what: block(&positional[1..])? }),
        Some("blocked") => Ok(Cmd::Blocked),
        Some(other) => Err(format!("unknown subcommand '{other}'\n{USAGE}")),
    }
}

fn block(args: &[String]) -> Result<BlockWhat, String> {
    match args {
        [] => Err(format!("block needs an argument\n{USAGE}")),
        [kind, rest @ ..] if kind == "thread" => {
            let thread = rest.first().ok_or("block thread needs a thread code (wg/1234567 or 1234567)")?;
            Ok(BlockWhat::Thread { thread: thread.clone() })
        }
        [kind, rest @ ..] if kind == "keyword" => {
            let keyword = rest.join(" ");
            if keyword.trim().is_empty() {
                Err("block keyword needs the keyword text".into())
            } else {
                Ok(BlockWhat::Keyword { keyword })
            }
        }
        [path_or_url, ..] => Ok(BlockWhat::Image { path_or_url: path_or_url.clone() }),
    }
}

fn push_split(dst: &mut Vec<String>, v: &str) {
    for part in v.split(',') {
        let part = part.trim();
        if !part.is_empty() {
            dst.push(part.to_string());
        }
    }
}

const USAGE: &str = "
usage:
  muralis [--profile <name>] [--output <o1>[,o2]]
  muralis apply <path> [--output <o>]
  muralis local [--output <o1>[,o2]]    pick from the saved wallpapers
  muralis fav <path>
  muralis unfav <path>
  muralis profiles
  muralis shader [name|path|off]
  muralis block <stored-path|url>       never roll this image again
  muralis block thread <wg/123456|123456>  skip a whole thread
  muralis block keyword <text>          skip threads matching OP text
  muralis blocked                       list rules (edit ~/.local/share/muralis/blocklist.txt)
";

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd(line: &str) -> Result<Cmd, String> {
        parse(line.split_whitespace().map(str::to_string))
    }

    #[test]
    fn outputs_split_on_commas() {
        let Ok(Cmd::Reroll { outputs, profile }) = cmd("-o A,B --output=C --profile sky") else { panic!() };
        assert_eq!(outputs, ["A", "B", "C"]);
        assert_eq!(profile.as_deref(), Some("sky"));
    }

    #[test]
    fn block_kinds() {
        assert!(
            matches!(cmd("block thread wg/1"), Ok(Cmd::Block { what: BlockWhat::Thread { thread } }) if thread == "wg/1")
        );
        assert!(
            matches!(cmd("block keyword a b"), Ok(Cmd::Block { what: BlockWhat::Keyword { keyword } }) if keyword == "a b")
        );
        assert!(matches!(cmd("block a.jpg"), Ok(Cmd::Block { what: BlockWhat::Image { .. } })));
        for bad in ["block", "block thread", "block keyword", "apply", "nope", "--nope", "-o"] {
            assert!(cmd(bad).is_err(), "{bad}");
        }
    }
}
