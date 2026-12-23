//! `kuroko`: checks, plays, and exports a game from the command line, for
//! people, agents and CI.
//!
//! Every command prints lines for a person, or with `--json` one JSON
//! document on stdout. The exit code is 0 when all is well, 1 when the game
//! has a problem, and 2 when the command could not do its work.

mod check;
mod export;
mod freeze;
mod graph;
mod i18n;
mod init;
mod output;
mod playtest;
mod render;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use crate::output::{Outcome, Output};

#[derive(Parser)]
#[command(
    name = "kuroko",
    version,
    about = "Makes visual novels: check, graph, playtest, render, export"
)]
struct Cli {
    /// Print one JSON document on stdout
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Start a game: from a short story that is finished, or an empty one
    Init {
        /// The new folder
        dir: PathBuf,
        /// Begin with one empty scene instead of the finished story
        #[arg(long)]
        empty: bool,
        /// The game's title
        #[arg(long)]
        title: Option<String>,
        /// The game's reverse-DNS id, which also names its saves
        #[arg(long)]
        id: Option<String>,
    },
    /// Find problems in scripts, characters, assets and screens
    Check {
        /// The game's folder
        #[arg(default_value = ".")]
        dir: PathBuf,
    },
    /// Print the story's labels and the ways between them
    Graph {
        /// The game's folder
        #[arg(default_value = ".")]
        dir: PathBuf,
    },
    /// Play the story without a window
    Playtest {
        /// The game's folder
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// The options to choose, from 0, such as `0,1,0`
        #[arg(long, value_delimiter = ',', num_args = 0..=1, conflicts_with = "sweep")]
        route: Option<Vec<usize>>,
        /// What the calls on the route return, in turn, as a JSON list such as
        /// `[true, 3]`; those after it return their mocks
        #[arg(
            long,
            value_name = "JSON",
            requires = "route",
            conflicts_with = "sweep"
        )]
        returns: Option<String>,
        /// Try every option and see which endings can be reached (the default)
        #[arg(long)]
        sweep: bool,
    },
    /// Take a picture of the stage at a beat, without a window
    Render {
        /// The game's folder
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// The scene's id
        #[arg(long)]
        scene: String,
        /// The beat: its frozen id, a label, or a line of the scene's file
        /// (default: the scene's first beat)
        #[arg(long)]
        beat: Option<String>,
        /// The PNG file to write
        #[arg(long)]
        out: PathBuf,
        /// The picture's width in pixels (default: the stage's)
        #[arg(long, value_parser = clap::value_parser!(u32).range(16..=8192))]
        width: Option<u32>,
    },
    /// Give every beat an id that saves and translations hold on to
    FreezeIds {
        /// The game's folder
        #[arg(default_value = ".")]
        dir: PathBuf,
    },
    /// Translate the game
    I18n {
        #[command(subcommand)]
        command: I18n,
    },
    /// Make a folder that players can open
    Export {
        /// The game's folder
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// Where the game will run
        #[arg(long, value_enum)]
        target: export::Target,
        /// The folder to write
        #[arg(long)]
        out: PathBuf,
    },
}

#[derive(Subcommand)]
enum I18n {
    /// Write what players read to locales/<language>.json, and keep what is
    /// translated there
    Extract {
        /// The game's folder
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// The languages, such as `ja,zh-CN` (default: those of
        /// `locales.supported`)
        #[arg(long, value_delimiter = ',')]
        lang: Vec<String>,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let output = Output::new(cli.json);
    let outcome = match cli.command {
        Command::Init {
            dir,
            empty,
            title,
            id,
        } => init::run(&output, &dir, empty, title, id),
        Command::Check { dir } => check::run(&output, &dir),
        Command::Graph { dir } => graph::run(&output, &dir),
        Command::Playtest {
            dir,
            route,
            returns,
            sweep: _,
        } => playtest::run(&output, &dir, route, returns.as_deref()),
        Command::Render {
            dir,
            scene,
            beat,
            out,
            width,
        } => render::run(&output, &dir, scene, beat, &out, width),
        Command::FreezeIds { dir } => freeze::run(&output, &dir),
        Command::I18n {
            command: I18n::Extract { dir, lang },
        } => i18n::extract(&output, &dir, &lang),
        Command::Export { dir, target, out } => export::run(&output, &dir, target, &out),
    };
    match outcome {
        Ok(Outcome::Clean) => ExitCode::SUCCESS,
        Ok(Outcome::Problems) => ExitCode::from(1),
        Err(error) => {
            output.error(&error);
            ExitCode::from(2)
        }
    }
}
