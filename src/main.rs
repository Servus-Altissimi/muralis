mod apply;
mod aspect;
mod balance;
mod block;
mod chan;
mod cli;
mod color;
mod config;
mod dirs;
mod history;
mod image_info;
mod local;
mod palette;
mod reddit;
mod rng;
mod roll;
mod select;
mod setter;
mod shaderwall;
mod source;
mod store;

use std::process::ExitCode;

use crate::cli::Cmd;
use crate::config::load_config;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[tokio::main]
async fn main() -> ExitCode {
    let cmd = match cli::parse(std::env::args().skip(1)) {
        Ok(cmd) => cmd,
        Err(msg) => {
            eprintln!("{msg}");
            return ExitCode::from(2);
        }
    };
    let done = match cmd {
        Cmd::Reroll { outputs, profile } => roll::run(&outputs, profile.as_deref()).await,
        Cmd::Apply { path, outputs } => local::apply(&path, outputs),
        Cmd::Local { outputs } => local::roll(&outputs).await,
        Cmd::Fav { path } => store::fav(&path).map(|p| println!("Saved to {}", p.display())),
        Cmd::Unfav { path } => store::unfav(&path).map(|p| println!("Removed {}", p.display())),
        Cmd::Profiles => {
            print_profiles();
            Ok(())
        }
        Cmd::Shader { arg } => shaderwall::run(arg.as_deref()),
        Cmd::Block { what } => block::add(&what),
        Cmd::Blocked => {
            block::print();
            Ok(())
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("muralis: {e}");
            ExitCode::FAILURE
        }
    }
}

fn print_profiles() {
    for c in &load_config().categories {
        let boards = c.chan_boards.iter().map(|b| format!("/{b}/"));
        let subs = c.reddit_subs.iter().map(|s| format!("r/{s}"));
        let sources: Vec<String> = boards.chain(subs).collect();
        let hours = c.hours.map_or("-".to_string(), |[s, e]| format!("{s:02}-{e:02}"));
        println!("{}\t{:.2}\t{}\t{hours}", c.name, c.weight, sources.join(","));
    }
}
