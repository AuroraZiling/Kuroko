//! `cargo xtask`: work on Kuroko itself.

mod check;
mod dist;
mod installer;
mod notes;

use std::path::PathBuf;

use clap::{Parser, Subcommand};
use kuroko_tools::player::Target;

#[derive(Parser)]
#[command(name = "cargo xtask", about = "Work on Kuroko itself")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run the checks that have to pass: the format, the lints and the tests of
    /// Rust, the core for browsers, and the checks and tests of the NSH
    /// packages. What they print goes to `target/check/`
    Check {
        /// Then also what takes minutes: exports with `nsh`, and the tests that
        /// open a window or package the player
        #[arg(long)]
        all: bool,
    },
    /// Make a release for this system: Studio with the command, the agents'
    /// server, `nsh` and the players, as an archive and, on Windows, an
    /// installer. Nothing is uploaded
    Dist {
        /// The folder for it; the players that other systems made
        /// (`player-*.tar.gz`) belong there first
        #[arg(long, default_value = "dist")]
        out: PathBuf,
        /// The players that travel with it, such as `windows,web` (default:
        /// all that can be made here); others are fetched when they are needed
        #[arg(long, value_delimiter = ',', value_parser = target)]
        players: Vec<Target>,
        /// Only make the archives of the players
        #[arg(long)]
        players_only: bool,
        /// The secret key that signs the list of the players; see `kuroko keys`
        #[arg(long, value_name = "FILE")]
        key: Option<PathBuf>,
        /// Where the files are uploaded to (default: the release `v<version>`
        /// on GitHub)
        #[arg(long)]
        url: Option<String>,
    },
}

fn target(name: &str) -> Result<Target, String> {
    let found = Target::ALL.into_iter().find(|target| target.name() == name);
    found.ok_or_else(|| "one of web, windows, macos, linux".to_owned())
}

fn main() -> anyhow::Result<()> {
    match Cli::parse().command {
        Command::Check { all } => check::run(all),
        Command::Dist {
            out,
            players,
            players_only,
            key,
            url,
        } => dist::run(&dist::Options {
            out,
            players,
            players_only,
            key,
            url,
        }),
    }
}
