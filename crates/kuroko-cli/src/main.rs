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
mod model;
mod output;
mod playtest;
mod psd;
mod release;
mod render;
mod stats;
mod voice;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use kuroko_tools::{patch, voices};

use crate::output::{Outcome, Output};

#[derive(Parser)]
#[command(
    name = "kuroko",
    version,
    about = "Makes visual novels: check, graph, playtest, render, export, release"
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
        /// What `@random` gives on the route, in turn, such as `6,1`; those
        /// after it give the lowest they can
        #[arg(
            long,
            value_name = "NUMBERS",
            value_delimiter = ',',
            allow_negative_numbers = true,
            requires = "route",
            conflicts_with = "sweep"
        )]
        rolls: Vec<i64>,
        /// What a variable starts as, such as `affection.rin=5`; may be given
        /// more than once
        #[arg(long, value_name = "NAME=VALUE", value_parser = playtest::assignment)]
        set: Vec<(String, String)>,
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
    /// Have the game spoken
    Voice {
        #[command(subcommand)]
        command: Voice,
    },
    /// Make a character out of the layers of a PSD file, or read it again when it
    /// changed: folders called `faces`, `outfits` and `poses` have a layer for
    /// each
    Psd {
        /// The file
        file: PathBuf,
        /// The game's folder
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// The character's id; the one the file is named after without it
        #[arg(long, value_name = "ID")]
        character: Option<String>,
    },
    /// Say what is in the model of a character: its motions, its parameters and
    /// what moves its mouth and its eyes
    Model {
        /// The character's id
        character: String,
        /// The game's folder
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// A model to take into the game for them first, with all that belongs
        /// to it
        #[arg(long, value_name = "FILE")]
        from: Option<PathBuf>,
    },
    /// Count what there is to read, by scene, by character and by language
    Stats {
        /// The game's folder
        #[arg(default_value = ".")]
        dir: PathBuf,
    },
    /// Make a folder that players can open, or a pack for those who have an
    /// earlier one
    Export {
        /// The game's folder
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// Where the game will run
        #[arg(
            long,
            value_enum,
            required_unless_present = "patch_from",
            conflicts_with = "patch_from"
        )]
        target: Option<export::Target>,
        /// The folder to write
        #[arg(long)]
        out: PathBuf,
        /// Make a pack with what changed since the export in this folder
        #[arg(long, value_name = "EXPORT", requires = "key")]
        patch_from: Option<PathBuf>,
        /// The secret key that signs the pack; see `kuroko keys`
        #[arg(long, value_name = "FILE", requires = "patch_from")]
        key: Option<PathBuf>,
        /// Make it extra content with this id, which leaves the game's version
        /// as it is, instead of a patch
        #[arg(long, value_name = "ID", requires = "patch_from")]
        extra: Option<String>,
        /// What the player calls the pack
        #[arg(long, requires = "patch_from")]
        title: Option<String>,
        /// The versions of the game it can lie over, such as `>=1.2.0, <2`
        /// (default: that of the export, for extra content `^1.2.0`)
        #[arg(long, value_name = "VERSIONS", requires = "patch_from")]
        fits: Option<String>,
    },
    /// Make the pair of keys that signs updates and packs
    Keys {
        /// The new files, without `.secret` and `.pub`; not in a game's folder
        path: PathBuf,
    },
    /// Make the archives of a version to upload, and what tells players of it
    Release {
        /// The game's folder
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// The systems, such as `windows,linux,web`; archives of this version
        /// that are in the folder already count as well
        #[arg(long, value_enum, value_delimiter = ',')]
        target: Vec<export::Target>,
        /// The folder with the archives of every version; players of the last
        /// three there then fetch only what changed
        #[arg(long)]
        out: PathBuf,
        /// The secret key, for a game with `updates`
        #[arg(long, value_name = "FILE")]
        key: Option<PathBuf>,
        /// A text file that says what is new
        #[arg(long, value_name = "FILE")]
        notes: Option<PathBuf>,
        /// Where the files are uploaded to (default: the release `v<version>`
        /// on GitHub, or beside `latest.json`)
        #[arg(long, value_name = "URL")]
        base_url: Option<String>,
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
        /// Write the words of the player's menus too: to translate them into a
        /// language they do not speak, or to have others
        #[arg(long)]
        menu: bool,
    },
    /// Write a translation for a spreadsheet (`.csv`) or a translator's
    /// program (`.po`)
    Export {
        /// The game's folder
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// The language, such as `ja`
        #[arg(long)]
        lang: String,
        /// The file to write
        #[arg(long, value_name = "FILE")]
        out: PathBuf,
    },
    /// Take in what came back from one, and say what it lost on the way
    Import {
        /// The game's folder
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// The language, such as `ja`
        #[arg(long)]
        lang: String,
        /// The file to read
        #[arg(long, value_name = "FILE")]
        from: PathBuf,
    },
}

#[derive(Subcommand)]
enum Voice {
    /// Write what each voice actor reads, with the names their files get
    Script {
        /// The game's folder
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// The folder to write
        #[arg(long, value_name = "FOLDER")]
        out: PathBuf,
        /// A translation instead of the language of the scripts
        #[arg(long)]
        lang: Option<String>,
        /// Only these characters, by id
        #[arg(long, value_delimiter = ',', value_name = "ID")]
        speaker: Vec<String>,
        /// Only lines without a recording
        #[arg(long)]
        missing: bool,
    },
    /// Take a folder of recordings into the game, each called after the id of
    /// its line
    Import {
        /// The game's folder
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// The folder with the recordings
        #[arg(long, value_name = "FOLDER")]
        from: PathBuf,
        /// A translation instead of the language of the scripts
        #[arg(long)]
        lang: Option<String>,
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
            rolls,
            set,
            sweep: _,
        } => playtest::run(&output, &dir, route, returns.as_deref(), rolls, set),
        Command::Render {
            dir,
            scene,
            beat,
            out,
            width,
        } => render::run(&output, &dir, scene, beat, &out, width),
        Command::FreezeIds { dir } => freeze::run(&output, &dir),
        Command::I18n {
            command: I18n::Extract { dir, lang, menu },
        } => i18n::extract(&output, &dir, &lang, menu),
        Command::I18n {
            command: I18n::Export { dir, lang, out },
        } => i18n::export(&output, &dir, &lang, &out),
        Command::I18n {
            command: I18n::Import { dir, lang, from },
        } => i18n::import(&output, &dir, &lang, &from),
        Command::Voice {
            command:
                Voice::Script {
                    dir,
                    out,
                    lang,
                    speaker,
                    missing,
                },
        } => {
            let wanted = voices::Wanted {
                speakers: speaker,
                missing,
            };
            voice::script(&output, &dir, lang.as_deref(), &wanted, &out)
        }
        Command::Voice {
            command: Voice::Import { dir, from, lang },
        } => voice::import(&output, &dir, lang.as_deref(), &from),
        Command::Psd {
            file,
            dir,
            character,
        } => psd::run(&output, &dir, character.as_deref(), &file),
        Command::Model {
            character,
            dir,
            from,
        } => model::run(&output, &dir, &character, from.as_deref()),
        Command::Stats { dir } => stats::run(&output, &dir),
        Command::Export {
            dir,
            target: Some(target),
            out,
            ..
        } => export::run(&output, &dir, target, &out),
        Command::Export {
            dir,
            target: None,
            out,
            patch_from,
            key,
            extra,
            title,
            fits,
        } => {
            let options = patch::Options {
                from: patch_from.unwrap_or_default(),
                key: key.unwrap_or_default(),
                extra,
                title,
                fits,
            };
            release::patch(&output, &dir, &options, &out)
        }
        Command::Keys { path } => release::keys(&output, &path),
        Command::Release {
            dir,
            target,
            out,
            key,
            notes,
            base_url,
        } => release::release(&output, &dir, target, key, notes, base_url, &out),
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
